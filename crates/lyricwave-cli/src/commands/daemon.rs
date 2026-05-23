use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use lyricwave_core::pipeline::{
    DaemonEvent, FileAsrBuildContext, LanguageTag, TranscriptEvent, TranslatorBuildContext,
    build_file_asr, build_translator,
};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::sync::broadcast;

#[derive(Clone)]
enum DaemonSource {
    Text(String),
    Audio(PathBuf),
}

#[allow(clippy::too_many_arguments)]
pub fn run(
    text: Vec<String>,
    text_file: Option<&PathBuf>,
    audio: Vec<PathBuf>,
    asr_provider: &str,
    vibevoice_dir: Option<&PathBuf>,
    model_path: &str,
    python_bin: &str,
    openai_model: &str,
    source_lang: &str,
    target_lang: &str,
    translator_provider: &str,
    no_translate: bool,
    interval_ms: u64,
    count: Option<u32>,
) -> Result<()> {
    let sources = collect_sources(text, text_file, audio, true)?;
    emit_event(&DaemonEvent::Status {
        message: "daemon started".to_string(),
        emitted_at_ms: DaemonEvent::now_ms(),
    })?;

    let events = build_events(
        &sources,
        asr_provider,
        vibevoice_dir,
        model_path,
        python_bin,
        openai_model,
        source_lang,
        target_lang,
        translator_provider,
        no_translate,
        count,
    )?;

    for event in events {
        emit_event(&DaemonEvent::Transcript {
            payload: event,
            emitted_at_ms: DaemonEvent::now_ms(),
        })?;
        thread::sleep(Duration::from_millis(interval_ms));
    }

    emit_event(&DaemonEvent::Status {
        message: "daemon finished".to_string(),
        emitted_at_ms: DaemonEvent::now_ms(),
    })?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn serve(
    text: Vec<String>,
    text_file: Option<&PathBuf>,
    audio: Vec<PathBuf>,
    asr_provider: &str,
    vibevoice_dir: Option<&PathBuf>,
    model_path: &str,
    python_bin: &str,
    openai_model: &str,
    host: &str,
    port: u16,
    source_lang: &str,
    target_lang: &str,
    translator_provider: &str,
    no_translate: bool,
    interval_ms: u64,
) -> Result<()> {
    let sources = collect_sources(text, text_file, audio, false)?;
    let bind_addr = format!("{host}:{port}");
    let listener = TcpListener::bind(&bind_addr)
        .await
        .with_context(|| format!("failed to bind daemon server at {bind_addr}"))?;

    println!("daemon tcp json stream listening on {bind_addr}");

    let (tx, _) = broadcast::channel::<String>(256);
    let producer_tx = tx.clone();
    let asr_provider = asr_provider.to_string();
    let vibevoice_dir = vibevoice_dir.cloned();
    let model_path = model_path.to_string();
    let python_bin = python_bin.to_string();
    let openai_model = openai_model.to_string();
    let source_lang = source_lang.to_string();
    let target_lang = target_lang.to_string();
    let translator_provider = translator_provider.to_string();

    tokio::task::spawn_blocking(move || {
        send_line(
            &producer_tx,
            &DaemonEvent::Status {
                message: "daemon started".to_string(),
                emitted_at_ms: DaemonEvent::now_ms(),
            },
        );

        match build_events(
            &sources,
            &asr_provider,
            vibevoice_dir.as_ref(),
            &model_path,
            &python_bin,
            &openai_model,
            &source_lang,
            &target_lang,
            &translator_provider,
            no_translate,
            None,
        ) {
            Ok(events) => {
                for event in events {
                    send_line(
                        &producer_tx,
                        &DaemonEvent::Transcript {
                            payload: event,
                            emitted_at_ms: DaemonEvent::now_ms(),
                        },
                    );
                    thread::sleep(Duration::from_millis(interval_ms));
                }
                send_line(
                    &producer_tx,
                    &DaemonEvent::Status {
                        message: "daemon finished".to_string(),
                        emitted_at_ms: DaemonEvent::now_ms(),
                    },
                );
            }
            Err(err) => send_line(
                &producer_tx,
                &DaemonEvent::Error {
                    message: err.to_string(),
                    emitted_at_ms: DaemonEvent::now_ms(),
                },
            ),
        }
    });

    loop {
        let (mut socket, peer) = listener.accept().await?;
        let mut rx = tx.subscribe();
        println!("client connected: {peer}");
        tokio::spawn(async move {
            while let Ok(line) = rx.recv().await {
                if socket.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
                if socket.write_all(b"\n").await.is_err() {
                    break;
                }
            }
        });
    }
}

fn collect_sources(
    text: Vec<String>,
    text_file: Option<&PathBuf>,
    audio: Vec<PathBuf>,
    read_stdin_if_empty: bool,
) -> Result<Vec<DaemonSource>> {
    let mut sources = Vec::new();
    sources.extend(text.into_iter().map(DaemonSource::Text));

    if let Some(path) = text_file {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read text file {}", path.display()))?;
        sources.extend(
            content
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(|line| DaemonSource::Text(line.to_string())),
        );
    }

    sources.extend(audio.into_iter().map(DaemonSource::Audio));

    if sources.is_empty() && read_stdin_if_empty {
        let mut input = String::new();
        io::stdin()
            .read_to_string(&mut input)
            .context("failed to read daemon text from stdin")?;
        sources.extend(
            input
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(|line| DaemonSource::Text(line.to_string())),
        );
    }

    if sources.is_empty() {
        return Err(anyhow::anyhow!(
            "daemon requires at least one event source: --text, --text-file, --audio, or stdin for daemon run"
        ));
    }

    Ok(sources)
}

#[allow(clippy::too_many_arguments)]
fn build_events(
    sources: &[DaemonSource],
    asr_provider: &str,
    vibevoice_dir: Option<&PathBuf>,
    model_path: &str,
    python_bin: &str,
    openai_model: &str,
    source_lang: &str,
    target_lang: &str,
    translator_provider: &str,
    no_translate: bool,
    count: Option<u32>,
) -> Result<Vec<TranscriptEvent>> {
    let needs_asr = sources
        .iter()
        .any(|source| matches!(source, DaemonSource::Audio(_)));
    let asr = if needs_asr {
        Some(
            build_file_asr(
                asr_provider,
                FileAsrBuildContext::from_env(
                    python_bin,
                    vibevoice_dir.cloned(),
                    model_path,
                    openai_model,
                ),
            )
            .map_err(anyhow::Error::msg)?,
        )
    } else {
        None
    };
    let translator = if no_translate {
        None
    } else {
        Some(
            build_translator(translator_provider, TranslatorBuildContext::from_env())
                .map_err(anyhow::Error::msg)?,
        )
    };

    let limit = count.unwrap_or(u32::MAX) as usize;
    let mut events = Vec::new();
    for source in sources.iter().take(limit) {
        let (text, duration_ms) = match source {
            DaemonSource::Text(text) => (text.clone(), default_text_duration_ms()),
            DaemonSource::Audio(path) => {
                let asr = asr
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("audio source requires ASR provider"))?;
                let text = asr
                    .transcribe_file(path)
                    .map_err(anyhow::Error::msg)
                    .with_context(|| format!("{} failed for {}", asr.name(), path.display()))?;
                let duration_ms = audio_duration_ms(path).unwrap_or(default_text_duration_ms());
                (text, duration_ms)
            }
        };
        let translated_text = match &translator {
            Some(translator) => Some(
                translator
                    .translate(&text, target_lang)
                    .map_err(anyhow::Error::msg)?,
            ),
            None => None,
        };
        events.push(TranscriptEvent {
            source_text: text,
            translated_text,
            source_language: Some(LanguageTag(source_lang.to_string())),
            target_language: Some(LanguageTag(target_lang.to_string())),
            start_ms: 0,
            end_ms: duration_ms.max(1),
            is_final: true,
        });
    }

    Ok(events)
}

fn emit_event(event: &DaemonEvent) -> Result<()> {
    println!("{}", serde_json::to_string(event)?);
    Ok(())
}

fn send_line(tx: &broadcast::Sender<String>, event: &DaemonEvent) {
    if let Ok(line) = serde_json::to_string(event) {
        let _ = tx.send(line);
    }
}

fn audio_duration_ms(path: &Path) -> Option<u64> {
    let reader = hound::WavReader::open(path).ok()?;
    let spec = reader.spec();
    if spec.sample_rate == 0 || spec.channels == 0 {
        return None;
    }

    Some(
        ((reader.duration() as f64 / spec.channels as f64 / spec.sample_rate as f64) * 1000.0)
            .round() as u64,
    )
}

fn default_text_duration_ms() -> u64 {
    1_200
}

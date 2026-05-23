use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use lyricwave_core::audio::{AudioBackend, CaptureFormat};
use lyricwave_core::audio_processing::{AudioProcessRequest, process_wav};
use lyricwave_core::pipeline::{
    FileAsrBuildContext, LanguageTag, MockAsrProvider, MockTranslatorProvider, TranscriptEvent,
    TranslatorBuildContext, build_file_asr, build_text_asr, build_translator,
};
use lyricwave_core::service::PipelineService;
use lyricwave_core::subtitles::{SubtitleFormat, SubtitleText, write_subtitles};
use serde_json::json;

use crate::commands::capture;

pub fn demo(
    text: &str,
    source_lang: &str,
    target_lang: &str,
    asr_provider: &str,
    translator_provider: &str,
) -> Result<()> {
    let asr = build_text_asr(asr_provider).map_err(anyhow::Error::msg)?;
    let translator = build_translator(translator_provider, TranslatorBuildContext::from_env())
        .map_err(anyhow::Error::msg)?;
    let transcribed = asr.transcribe_text(text);
    let translated = translator
        .translate(&transcribed, target_lang)
        .map_err(anyhow::Error::msg)?;

    let service = PipelineService::new(MockAsrProvider, MockTranslatorProvider, 64);
    let mut evt = service.process_text(&transcribed, source_lang, target_lang);
    evt.translated_text = Some(translated);

    println!("asr_provider: {}", asr.name());
    println!("translator_provider: {}", translator.name());
    println!("source: {}", evt.source_text);
    println!("translation: {}", evt.translated_text.unwrap_or_default());
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn asr_file(
    audio: &Path,
    asr_provider: &str,
    vibevoice_dir: Option<&PathBuf>,
    model_path: &str,
    python_bin: &str,
    openai_model: &str,
    source_lang: &str,
    target_lang: &str,
    translator_provider: &str,
    no_translate: bool,
    subtitle_out: Option<&PathBuf>,
    subtitle_format: SubtitleFormat,
    subtitle_text: SubtitleText,
    event_out: Option<&PathBuf>,
) -> Result<()> {
    let asr = build_file_asr(
        asr_provider,
        FileAsrBuildContext::from_env(python_bin, vibevoice_dir.cloned(), model_path, openai_model),
    )
    .map_err(anyhow::Error::msg)?;

    let source_text = asr
        .transcribe_file(audio)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("{} failed for {}", asr.name(), audio.display()))?;

    println!("asr_provider: {}", asr.name());
    println!("source: {source_text}");

    let translated = if !no_translate {
        let translator = build_translator(translator_provider, TranslatorBuildContext::from_env())
            .map_err(anyhow::Error::msg)?;
        let translated = translator
            .translate(&source_text, target_lang)
            .map_err(anyhow::Error::msg)?;
        println!("translator: {}", translator.name());
        println!("translation: {translated}");
        Some(translated)
    } else {
        None
    };

    println!("source_lang_hint: {source_lang}");
    println!("target_lang: {target_lang}");

    let duration_ms = audio_duration_ms(audio).unwrap_or(default_subtitle_duration_ms());
    let event = transcript_event(
        source_text.clone(),
        translated,
        source_lang,
        target_lang,
        duration_ms,
    );

    if let Some(path) = subtitle_out {
        write_subtitles(
            path,
            std::slice::from_ref(&event),
            subtitle_format,
            subtitle_text,
        )
        .with_context(|| format!("failed to write subtitles to {}", path.display()))?;
        println!("subtitle_file: {}", path.display());
    }
    if let Some(path) = event_out {
        write_transcript_events(path, std::slice::from_ref(&event))?;
        println!("event_file: {}", path.display());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn run_once(
    backend: &dyn AudioBackend,
    seconds: u32,
    audio_out: Option<&PathBuf>,
    keep_temp_audio: bool,
    preprocess_audio: bool,
    preprocess_target_dbfs: f32,
    preprocess_silence_threshold_dbfs: f32,
    asr_provider: &str,
    vibevoice_dir: Option<&PathBuf>,
    model_path: &str,
    python_bin: &str,
    openai_model: &str,
    source_lang: &str,
    target_lang: &str,
    translator_provider: &str,
    no_translate: bool,
    input_device: Option<String>,
    prefer_loopback: bool,
    sample_rate: Option<u32>,
    channels: Option<u16>,
    subtitle_out: Option<&PathBuf>,
    subtitle_format: SubtitleFormat,
    subtitle_text: SubtitleText,
    event_out: Option<&PathBuf>,
) -> Result<()> {
    let asr = build_file_asr(
        asr_provider,
        FileAsrBuildContext::from_env(python_bin, vibevoice_dir.cloned(), model_path, openai_model),
    )
    .map_err(anyhow::Error::msg)?;
    let translator = if no_translate {
        None
    } else {
        Some(
            build_translator(translator_provider, TranslatorBuildContext::from_env())
                .map_err(anyhow::Error::msg)?,
        )
    };

    let explicit_output = audio_out.cloned();
    let generated_temp = explicit_output.is_none();
    let capture_path = explicit_output.unwrap_or_else(temp_capture_path);

    let capture_report = capture::system(
        backend,
        Some(capture_path.clone()),
        false,
        Some(seconds),
        sample_rate,
        channels,
        CaptureFormat::Wav,
        input_device,
        prefer_loopback,
    )?;

    let generated_processed = preprocess_audio;
    let asr_audio_path = if preprocess_audio {
        let processed_path = temp_processed_path();
        process_wav(&AudioProcessRequest {
            input_path: capture_path.clone(),
            output_path: processed_path.clone(),
            normalize: true,
            target_peak_dbfs: preprocess_target_dbfs,
            trim_silence: true,
            silence_threshold_dbfs: preprocess_silence_threshold_dbfs,
            padding_ms: 120,
        })
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to preprocess {}", capture_path.display()))?;
        processed_path
    } else {
        capture_path.clone()
    };

    let source_text = asr
        .transcribe_file(&asr_audio_path)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("{} failed for {}", asr.name(), asr_audio_path.display()))?;
    let translated = translator
        .as_ref()
        .map(|translator| translator.translate(&source_text, target_lang))
        .transpose()
        .map_err(anyhow::Error::msg)?;
    let duration_ms = capture_duration_ms(&capture_report);
    let event = transcript_event(
        source_text.clone(),
        translated.clone(),
        source_lang,
        target_lang,
        duration_ms,
    );
    let subtitle_file = if let Some(path) = subtitle_out {
        write_subtitles(
            path,
            std::slice::from_ref(&event),
            subtitle_format,
            subtitle_text,
        )
        .with_context(|| format!("failed to write subtitles to {}", path.display()))?;
        Some(path.display().to_string())
    } else {
        None
    };
    let event_file = if let Some(path) = event_out {
        write_transcript_events(path, std::slice::from_ref(&event))?;
        Some(path.display().to_string())
    } else {
        None
    };

    let output = json!({
        "capture_file": capture_path.display().to_string(),
        "asr_audio_file": asr_audio_path.display().to_string(),
        "subtitle_file": subtitle_file,
        "event_file": event_file,
        "capture": {
            "samples": capture_report.captured_samples,
            "sample_rate": capture_report.sample_rate,
            "channels": capture_report.channels,
            "selected_input_device": {
                "id": capture_report.selected_input_device.id,
                "name": capture_report.selected_input_device.name,
                "is_default": capture_report.selected_input_device.is_default,
                "loopback_score": capture_report.selected_input_device.loopback_score,
                "is_loopback_candidate": capture_report.selected_input_device.is_loopback_candidate
            },
            "selection_reason": capture_report.selection_reason
        },
        "asr_provider": asr.name(),
        "translator_provider": translator.as_ref().map(|translator| translator.name()),
        "source_lang_hint": source_lang,
        "target_lang": target_lang,
        "source_text": source_text,
        "translated_text": translated,
    });
    println!("{}", serde_json::to_string_pretty(&output)?);

    if generated_temp && !keep_temp_audio {
        let _ = std::fs::remove_file(&capture_path);
    }
    if generated_processed {
        let _ = std::fs::remove_file(&asr_audio_path);
    }

    Ok(())
}

pub fn events_to_subtitles(
    events_path: &Path,
    out: &Path,
    subtitle_format: SubtitleFormat,
    subtitle_text: SubtitleText,
) -> Result<()> {
    let text = std::fs::read_to_string(events_path)
        .with_context(|| format!("failed to read {}", events_path.display()))?;
    let events: Vec<TranscriptEvent> = serde_json::from_str(&text)
        .with_context(|| format!("failed to parse {}", events_path.display()))?;
    if events.is_empty() {
        return Err(anyhow::anyhow!(
            "event file has no transcript events: {}",
            events_path.display()
        ));
    }
    write_subtitles(out, &events, subtitle_format, subtitle_text)
        .with_context(|| format!("failed to write subtitles to {}", out.display()))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "event_file": events_path.display().to_string(),
            "subtitle_file": out.display().to_string(),
            "events": events.len(),
            "format": subtitle_format_name(subtitle_format),
        }))?
    );
    Ok(())
}

fn temp_capture_path() -> PathBuf {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("lyricwave-capture-{ms}.wav"))
}

fn temp_processed_path() -> PathBuf {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("lyricwave-processed-{ms}.wav"))
}

fn transcript_event(
    source_text: String,
    translated_text: Option<String>,
    source_lang: &str,
    target_lang: &str,
    duration_ms: u64,
) -> TranscriptEvent {
    TranscriptEvent {
        source_text,
        translated_text,
        source_language: Some(LanguageTag(source_lang.to_string())),
        target_language: Some(LanguageTag(target_lang.to_string())),
        start_ms: 0,
        end_ms: duration_ms.max(1),
        is_final: true,
    }
}

fn write_transcript_events(path: &Path, events: &[TranscriptEvent]) -> Result<()> {
    let text = serde_json::to_string_pretty(events)?;
    std::fs::write(path, text).with_context(|| format!("failed to write {}", path.display()))
}

fn subtitle_format_name(format: SubtitleFormat) -> &'static str {
    match format {
        SubtitleFormat::Srt => "srt",
        SubtitleFormat::Vtt => "vtt",
        SubtitleFormat::Lrc => "lrc",
    }
}

fn capture_duration_ms(report: &lyricwave_core::audio::CaptureReport) -> u64 {
    if report.sample_rate == 0 || report.channels == 0 {
        return default_subtitle_duration_ms();
    }

    ((report.captured_samples as f64 / report.channels as f64 / report.sample_rate as f64) * 1000.0)
        .round() as u64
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

fn default_subtitle_duration_ms() -> u64 {
    5_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcript_event_clamps_duration() {
        let event = transcript_event("hello".to_string(), None, "auto", "zh", 0);
        assert_eq!(event.start_ms, 0);
        assert_eq!(event.end_ms, 1);
        assert_eq!(event.source_text, "hello");
    }
}

use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};

use anyhow::{Context, Result};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use lyricwave_core::ai::{OpenAiTextRequest, openai_text};
use lyricwave_core::lyrics::LrcLibClient;
use lyricwave_core::mux::{MuxContainer, MuxRequest, Muxer, NativeMuxer};
use lyricwave_core::pipeline::{
    DaemonEvent, FileAsrBuildContext, LanguageTag, TranscriptEvent, TranslatorBuildContext,
    asr_file_providers, build_file_asr, build_translator, translator_providers,
};
use lyricwave_core::subtitles::{SubtitleFormat, SubtitleText, write_subtitles};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::time::{Duration, sleep};

#[derive(Clone)]
struct AppState {
    default_openai_model: String,
    auth_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AsrFileRequest {
    audio: PathBuf,
    #[serde(default = "default_asr_provider")]
    asr_provider: String,
    vibevoice_dir: Option<PathBuf>,
    #[serde(default = "default_model_path")]
    model_path: String,
    #[serde(default = "default_python_bin")]
    python_bin: String,
    openai_model: Option<String>,
    #[serde(default = "default_source_lang")]
    source_lang: String,
    #[serde(default = "default_target_lang")]
    target_lang: String,
    #[serde(default = "default_translator_provider")]
    translator_provider: String,
    #[serde(default)]
    no_translate: bool,
    subtitle_out: Option<PathBuf>,
    subtitle_format: Option<String>,
    subtitle_text: Option<String>,
    event_out: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
struct AiTextRequest {
    text: String,
    instructions: String,
    #[serde(default = "default_ai_model")]
    model: String,
    max_output_tokens: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct MediaMuxRequest {
    audio: Option<PathBuf>,
    visual: Option<PathBuf>,
    out: PathBuf,
}

#[derive(Debug, Deserialize)]
struct LyricsSearchQuery {
    q: Option<String>,
    track_name: Option<String>,
    artist_name: Option<String>,
    album_name: Option<String>,
    #[serde(default)]
    include_lyrics: bool,
}

#[derive(Debug, Deserialize)]
struct EventWsQuery {
    /// Newline-separated transcript events to stream as daemon JSON.
    text: Option<String>,
    /// Audio files to transcribe and stream as daemon JSON transcript events.
    #[serde(default)]
    audio: Vec<PathBuf>,
    #[serde(default = "default_asr_provider")]
    asr_provider: String,
    vibevoice_dir: Option<PathBuf>,
    #[serde(default = "default_model_path")]
    model_path: String,
    #[serde(default = "default_python_bin")]
    python_bin: String,
    openai_model: Option<String>,
    #[serde(default = "default_source_lang")]
    source_lang: String,
    #[serde(default = "default_target_lang")]
    target_lang: String,
    #[serde(default = "default_translator_provider")]
    translator_provider: String,
    #[serde(default)]
    no_translate: bool,
    #[serde(default = "default_event_interval_ms")]
    interval_ms: u64,
    /// Optional token for browser WebSocket clients that cannot set Authorization headers.
    token: Option<String>,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

pub async fn run(
    host: &str,
    port: u16,
    auth_token: Option<String>,
    tls_cert: Option<PathBuf>,
    tls_key: Option<PathBuf>,
) -> Result<()> {
    let state = AppState {
        default_openai_model: "whisper-1".to_string(),
        auth_token: auth_token
            .or_else(|| std::env::var("LYRICWAVE_API_TOKEN").ok())
            .filter(|token| !token.trim().is_empty()),
    };
    let app = Router::new()
        .route("/health", get(health))
        .route("/providers", get(providers))
        .route("/asr-file", post(asr_file))
        .route("/ai-text", post(ai_text))
        .route("/media/mux", post(media_mux))
        .route("/lyrics/search", get(lyrics_search))
        .route("/lyrics/{id}", get(lyrics_get))
        .route("/events/ws", get(events_ws))
        .with_state(state);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .with_context(|| format!("invalid server bind address {host}:{port}"))?;
    match (tls_cert, tls_key) {
        (Some(cert), Some(key)) => {
            let _ = rustls::crypto::ring::default_provider().install_default();
            let config = axum_server::tls_rustls::RustlsConfig::from_pem_file(&cert, &key)
                .await
                .with_context(|| {
                    format!(
                        "failed to load TLS certificate/key {} {}",
                        cert.display(),
                        key.display()
                    )
                })?;
            println!("lyricwave https api listening on https://{addr}");
            axum_server::bind_rustls(addr, config)
                .serve(app.into_make_service())
                .await
                .context("lyricwave https api failed")
        }
        (None, None) => {
            let listener = tokio::net::TcpListener::bind(addr)
                .await
                .with_context(|| format!("failed to bind server at {addr}"))?;

            println!("lyricwave http api listening on http://{addr}");
            axum::serve(listener, app)
                .await
                .context("lyricwave http api failed")
        }
        _ => Err(anyhow::anyhow!(
            "--tls-cert and --tls-key must be provided together"
        )),
    }
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "service": "lyricwave",
    }))
}

async fn providers(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_auth_header(&state, &headers)?;
    Ok(Json(json!({
        "file_asr": asr_file_providers().into_iter().map(provider_json).collect::<Vec<_>>(),
        "translator": translator_providers().into_iter().map(provider_json).collect::<Vec<_>>()
    })))
}

async fn asr_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<AsrFileRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_auth_header(&state, &headers)?;
    tokio::task::spawn_blocking(move || transcribe(request, state))
        .await
        .map_err(|err| ApiError::internal(format!("ASR task failed: {err}")))?
        .map(Json)
}

async fn ai_text(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<AiTextRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_auth_header(&state, &headers)?;
    tokio::task::spawn_blocking(move || run_ai_text(request))
        .await
        .map_err(|err| ApiError::internal(format!("AI text task failed: {err}")))?
        .map(Json)
}

async fn media_mux(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<MediaMuxRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_auth_header(&state, &headers)?;
    tokio::task::spawn_blocking(move || run_media_mux(request))
        .await
        .map_err(|err| ApiError::internal(format!("media mux task failed: {err}")))?
        .map(Json)
}

async fn lyrics_search(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<LyricsSearchQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_auth_header(&state, &headers)?;
    tokio::task::spawn_blocking(move || {
        let mut records = LrcLibClient::new()
            .search(
                query.q.as_deref(),
                query.track_name.as_deref(),
                query.artist_name.as_deref(),
                query.album_name.as_deref(),
            )
            .map_err(|err| ApiError::bad_request(err.to_string()))?;
        if !query.include_lyrics {
            for record in &mut records {
                record.plain_lyrics = None;
                record.synced_lyrics = None;
            }
        }
        Ok(json!(records))
    })
    .await
    .map_err(|err| ApiError::internal(format!("lyrics search task failed: {err}")))?
    .map(Json)
}

async fn lyrics_get(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_auth_header(&state, &headers)?;
    tokio::task::spawn_blocking(move || {
        LrcLibClient::new()
            .get_by_id(id)
            .map(|record| json!(record))
            .map_err(|err| ApiError::bad_request(err.to_string()))
    })
    .await
    .map_err(|err| ApiError::internal(format!("lyrics get task failed: {err}")))?
    .map(Json)
}

async fn events_ws(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<EventWsQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    require_auth_header_or_query(&state, &headers, query.token.as_deref())?;
    Ok(ws
        .on_upgrade(move |socket| stream_events(socket, query, state))
        .into_response())
}

async fn stream_events(mut socket: WebSocket, query: EventWsQuery, state: AppState) {
    let _ = send_ws_event(
        &mut socket,
        &DaemonEvent::Status {
            message: "websocket event stream started".to_string(),
            emitted_at_ms: DaemonEvent::now_ms(),
        },
    )
    .await;

    let interval_ms = query.interval_ms;
    let events =
        tokio::task::spawn_blocking(move || build_ws_transcript_events(query, state)).await;
    let events = match events {
        Ok(Ok(events)) => events,
        Ok(Err(message)) => {
            let _ = send_ws_event(
                &mut socket,
                &DaemonEvent::Error {
                    message,
                    emitted_at_ms: DaemonEvent::now_ms(),
                },
            )
            .await;
            Vec::new()
        }
        Err(err) => {
            let _ = send_ws_event(
                &mut socket,
                &DaemonEvent::Error {
                    message: format!("websocket ASR task failed: {err}"),
                    emitted_at_ms: DaemonEvent::now_ms(),
                },
            )
            .await;
            Vec::new()
        }
    };

    for event in events {
        if send_ws_event(
            &mut socket,
            &DaemonEvent::Transcript {
                payload: event,
                emitted_at_ms: DaemonEvent::now_ms(),
            },
        )
        .await
        .is_err()
        {
            return;
        }
        sleep(Duration::from_millis(interval_ms)).await;
    }

    let _ = send_ws_event(
        &mut socket,
        &DaemonEvent::Status {
            message: "websocket event stream finished".to_string(),
            emitted_at_ms: DaemonEvent::now_ms(),
        },
    )
    .await;
    let _ = socket.send(Message::Close(None)).await;
}

async fn send_ws_event(socket: &mut WebSocket, event: &DaemonEvent) -> Result<(), axum::Error> {
    let line = serde_json::to_string(event).unwrap_or_else(|_| "{}".to_string());
    socket.send(Message::Text(line.into())).await
}

fn build_ws_transcript_events(
    query: EventWsQuery,
    state: AppState,
) -> Result<Vec<TranscriptEvent>, String> {
    let translator = if query.no_translate {
        None
    } else {
        Some(
            build_translator(
                &query.translator_provider,
                TranslatorBuildContext::from_env(),
            )
            .map_err(|err| format!("failed to build translator: {err}"))?,
        )
    };
    let asr = if query.audio.is_empty() {
        None
    } else {
        Some(
            build_file_asr(
                &query.asr_provider,
                FileAsrBuildContext::from_env(
                    &query.python_bin,
                    query.vibevoice_dir.clone(),
                    &query.model_path,
                    query
                        .openai_model
                        .as_deref()
                        .unwrap_or(&state.default_openai_model),
                ),
            )
            .map_err(|err| format!("failed to build ASR provider: {err}"))?,
        )
    };

    let mut events = Vec::new();
    let mut cursor_ms = 0u64;
    for line in query
        .text
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let duration_ms = query.interval_ms.max(1);
        events.push(transcript_event(
            line.to_string(),
            translate_optional(translator.as_deref(), line, &query.target_lang)?,
            &query.source_lang,
            &query.target_lang,
            cursor_ms,
            duration_ms,
        ));
        cursor_ms += duration_ms;
    }

    for path in query.audio {
        let asr = asr
            .as_ref()
            .ok_or_else(|| "audio source requires ASR provider".to_string())?;
        let source_text = asr
            .transcribe_file(&path)
            .map_err(|err| format!("{} failed for {}: {err}", asr.name(), path.display()))?;
        let duration_ms = audio_duration_ms(&path).unwrap_or(query.interval_ms.max(1));
        let translated_text =
            translate_optional(translator.as_deref(), &source_text, &query.target_lang)?;
        events.push(transcript_event(
            source_text,
            translated_text,
            &query.source_lang,
            &query.target_lang,
            cursor_ms,
            duration_ms.max(1),
        ));
        cursor_ms += duration_ms.max(1);
    }

    Ok(events)
}

fn transcript_event(
    source_text: String,
    translated_text: Option<String>,
    source_lang: &str,
    target_lang: &str,
    start_ms: u64,
    duration_ms: u64,
) -> TranscriptEvent {
    TranscriptEvent {
        source_text,
        translated_text,
        source_language: Some(LanguageTag(source_lang.to_string())),
        target_language: Some(LanguageTag(target_lang.to_string())),
        start_ms,
        end_ms: start_ms + duration_ms,
        is_final: true,
    }
}

fn translate_optional(
    translator: Option<&dyn lyricwave_core::pipeline::Translator>,
    text: &str,
    target_lang: &str,
) -> Result<Option<String>, String> {
    translator
        .map(|translator| translator.translate(text, target_lang))
        .transpose()
}

fn transcribe(request: AsrFileRequest, state: AppState) -> Result<serde_json::Value, ApiError> {
    let asr = build_file_asr(
        &request.asr_provider,
        FileAsrBuildContext::from_env(
            &request.python_bin,
            request.vibevoice_dir,
            &request.model_path,
            request
                .openai_model
                .as_deref()
                .unwrap_or(&state.default_openai_model),
        ),
    )
    .map_err(ApiError::bad_request)?;
    let source_text = asr
        .transcribe_file(&request.audio)
        .map_err(ApiError::bad_request)?;

    let translated_text = if request.no_translate {
        None
    } else {
        let translator = build_translator(
            &request.translator_provider,
            TranslatorBuildContext::from_env(),
        )
        .map_err(ApiError::bad_request)?;
        Some(
            translator
                .translate(&source_text, &request.target_lang)
                .map_err(ApiError::bad_request)?,
        )
    };

    let translator_provider = if request.no_translate {
        None
    } else {
        Some(request.translator_provider)
    };

    let duration_ms = audio_duration_ms(&request.audio).unwrap_or(default_subtitle_duration_ms());
    let event = transcript_event(
        source_text.clone(),
        translated_text.clone(),
        &request.source_lang,
        &request.target_lang,
        0,
        duration_ms.max(1),
    );
    let subtitle_file = if let Some(path) = &request.subtitle_out {
        let format = parse_subtitle_format(request.subtitle_format.as_deref())?;
        let text = parse_subtitle_text(request.subtitle_text.as_deref())?;
        write_subtitles(path, std::slice::from_ref(&event), format, text)
            .map_err(|err| ApiError::bad_request(format!("failed to write subtitles: {err}")))?;
        Some(path.display().to_string())
    } else {
        None
    };
    let event_file = if let Some(path) = &request.event_out {
        let text = serde_json::to_string_pretty(std::slice::from_ref(&event))
            .map_err(|err| ApiError::internal(format!("failed to encode events: {err}")))?;
        std::fs::write(path, text)
            .map_err(|err| ApiError::bad_request(format!("failed to write events: {err}")))?;
        Some(path.display().to_string())
    } else {
        None
    };

    Ok(json!({
        "audio": request.audio.display().to_string(),
        "asr_provider": asr.name(),
        "translator_provider": translator_provider,
        "source_lang_hint": request.source_lang,
        "target_lang": request.target_lang,
        "subtitle_file": subtitle_file,
        "event_file": event_file,
        "source_text": source_text,
        "translated_text": translated_text,
    }))
}

fn run_ai_text(request: AiTextRequest) -> Result<serde_json::Value, ApiError> {
    if request.text.trim().is_empty() {
        return Err(ApiError::bad_request("text is required".to_string()));
    }
    if request.instructions.trim().is_empty() {
        return Err(ApiError::bad_request(
            "instructions are required".to_string(),
        ));
    }
    let api_key = std::env::var("OPENAI_API_KEY")
        .map_err(|_| ApiError::bad_request("missing OPENAI_API_KEY".to_string()))?;
    let base_url =
        std::env::var("OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com".to_string());
    let output = openai_text(&OpenAiTextRequest {
        api_key,
        base_url,
        model: request.model.clone(),
        instructions: request.instructions,
        input: request.text,
        max_output_tokens: request.max_output_tokens,
    })
    .map_err(|err| ApiError::bad_request(err.to_string()))?;

    Ok(json!({
        "model": request.model,
        "output_text": output,
    }))
}

fn run_media_mux(request: MediaMuxRequest) -> Result<serde_json::Value, ApiError> {
    if request.audio.is_none() && request.visual.is_none() {
        return Err(ApiError::bad_request(
            "media mux requires audio and/or visual input".to_string(),
        ));
    }
    let report = NativeMuxer
        .mux(&MuxRequest {
            audio_path: request.audio.clone(),
            visual_path: request.visual.clone(),
            container: MuxContainer::from_output_path(&request.out),
            output_path: request.out.clone(),
        })
        .map_err(|err| ApiError::bad_request(err.to_string()))?;

    Ok(json!({
        "audio": request.audio.map(|path| path.display().to_string()),
        "visual": request.visual.map(|path| path.display().to_string()),
        "output": report.output_path.display().to_string(),
        "container": match report.container {
            MuxContainer::Mp4 => "mp4",
            MuxContainer::Mkv => "mkv",
        }
    }))
}

fn provider_json(provider: lyricwave_core::pipeline::ProviderDescriptor) -> serde_json::Value {
    json!({
        "id": provider.id,
        "capability": provider.capability,
        "mode": format!("{:?}", provider.mode),
        "requires_setup": provider.requires_setup,
        "note": provider.note,
    })
}

fn parse_subtitle_format(value: Option<&str>) -> Result<SubtitleFormat, ApiError> {
    match value.unwrap_or("srt").to_ascii_lowercase().as_str() {
        "srt" => Ok(SubtitleFormat::Srt),
        "vtt" => Ok(SubtitleFormat::Vtt),
        "lrc" => Ok(SubtitleFormat::Lrc),
        other => Err(ApiError::bad_request(format!(
            "unsupported subtitle_format: {other}"
        ))),
    }
}

fn parse_subtitle_text(value: Option<&str>) -> Result<SubtitleText, ApiError> {
    match value.unwrap_or("both").to_ascii_lowercase().as_str() {
        "source" => Ok(SubtitleText::Source),
        "translation" => Ok(SubtitleText::Translation),
        "both" => Ok(SubtitleText::Both),
        other => Err(ApiError::bad_request(format!(
            "unsupported subtitle_text: {other}"
        ))),
    }
}

fn audio_duration_ms(path: &FsPath) -> Option<u64> {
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

fn require_auth_header(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    require_auth_header_or_query(state, headers, None)
}

fn require_auth_header_or_query(
    state: &AppState,
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Result<(), ApiError> {
    let Some(expected) = &state.auth_token else {
        return Ok(());
    };
    let bearer = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim);
    if bearer == Some(expected.as_str()) || query_token.map(str::trim) == Some(expected.as_str()) {
        Ok(())
    } else {
        Err(ApiError::unauthorized())
    }
}

fn default_asr_provider() -> String {
    "vibevoice".to_string()
}

fn default_model_path() -> String {
    "microsoft/VibeVoice-ASR".to_string()
}

fn default_python_bin() -> String {
    "python".to_string()
}

fn default_target_lang() -> String {
    "zh".to_string()
}

fn default_source_lang() -> String {
    "auto".to_string()
}

fn default_event_interval_ms() -> u64 {
    1_000
}

fn default_translator_provider() -> String {
    "passthrough".to_string()
}

fn default_ai_model() -> String {
    "gpt-5.2".to_string()
}

fn default_subtitle_duration_ms() -> u64 {
    5_000
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn unauthorized() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: "missing or invalid API token".to_string(),
        }
    }

    fn bad_request(message: String) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message,
        }
    }

    fn internal(message: String) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::header::AUTHORIZATION;

    fn state_with_token(token: Option<&str>) -> AppState {
        AppState {
            default_openai_model: "whisper-1".to_string(),
            auth_token: token.map(ToOwned::to_owned),
        }
    }

    #[test]
    fn auth_allows_requests_when_token_is_not_configured() {
        let headers = HeaderMap::new();
        assert!(require_auth_header(&state_with_token(None), &headers).is_ok());
    }

    #[test]
    fn auth_accepts_bearer_token_header() {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, "Bearer secret".parse().unwrap());
        assert!(require_auth_header(&state_with_token(Some("secret")), &headers).is_ok());
    }

    #[test]
    fn auth_accepts_query_token_for_websocket_clients() {
        let headers = HeaderMap::new();
        assert!(
            require_auth_header_or_query(
                &state_with_token(Some("secret")),
                &headers,
                Some("secret")
            )
            .is_ok()
        );
    }

    #[test]
    fn auth_rejects_missing_token_when_configured() {
        let headers = HeaderMap::new();
        let err = require_auth_header(&state_with_token(Some("secret")), &headers)
            .expect_err("missing token should fail");
        assert_eq!(err.status, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn websocket_text_events_keep_timeline_order() {
        let events = build_ws_transcript_events(
            EventWsQuery {
                text: Some("first\nsecond".to_string()),
                audio: Vec::new(),
                asr_provider: "vibevoice".to_string(),
                vibevoice_dir: None,
                model_path: default_model_path(),
                python_bin: default_python_bin(),
                openai_model: None,
                source_lang: "auto".to_string(),
                target_lang: "zh".to_string(),
                translator_provider: default_translator_provider(),
                no_translate: true,
                interval_ms: 750,
                token: None,
            },
            state_with_token(None),
        )
        .expect("text event building should succeed");

        assert_eq!(events.len(), 2);
        assert_eq!(events[0].source_text, "first");
        assert_eq!(events[0].start_ms, 0);
        assert_eq!(events[0].end_ms, 750);
        assert_eq!(events[1].source_text, "second");
        assert_eq!(events[1].start_ms, 750);
        assert_eq!(events[1].end_ms, 1_500);
    }

    #[test]
    fn ai_text_rejects_empty_text_before_api_call() {
        let err = run_ai_text(AiTextRequest {
            text: " ".to_string(),
            instructions: "summarize".to_string(),
            model: default_ai_model(),
            max_output_tokens: None,
        })
        .expect_err("empty text should fail before OpenAI call");
        assert_eq!(err.status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn media_mux_rejects_empty_inputs_before_ffmpeg() {
        let err = run_media_mux(MediaMuxRequest {
            audio: None,
            visual: None,
            out: PathBuf::from("out.mp4"),
        })
        .expect_err("empty mux inputs should fail before ffmpeg");
        assert_eq!(err.status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn parses_subtitle_options() {
        assert!(matches!(
            parse_subtitle_format(None).unwrap(),
            SubtitleFormat::Srt
        ));
        assert!(matches!(
            parse_subtitle_format(Some("vtt")).unwrap(),
            SubtitleFormat::Vtt
        ));
        assert!(parse_subtitle_format(Some("ass")).is_err());
        assert!(matches!(
            parse_subtitle_text(None).unwrap(),
            SubtitleText::Both
        ));
        assert!(matches!(
            parse_subtitle_text(Some("source")).unwrap(),
            SubtitleText::Source
        ));
    }
}

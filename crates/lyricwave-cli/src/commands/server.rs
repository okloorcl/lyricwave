use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context, Result};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use lyricwave_core::lyrics::LrcLibClient;
use lyricwave_core::pipeline::{
    FileAsrBuildContext, TranslatorBuildContext, asr_file_providers, build_file_asr,
    build_translator, translator_providers,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone)]
struct AppState {
    default_openai_model: String,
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
    #[serde(default = "default_target_lang")]
    target_lang: String,
    #[serde(default = "default_translator_provider")]
    translator_provider: String,
    #[serde(default)]
    no_translate: bool,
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

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

pub async fn run(host: &str, port: u16) -> Result<()> {
    let state = AppState {
        default_openai_model: "whisper-1".to_string(),
    };
    let app = Router::new()
        .route("/health", get(health))
        .route("/providers", get(providers))
        .route("/asr-file", post(asr_file))
        .route("/lyrics/search", get(lyrics_search))
        .route("/lyrics/{id}", get(lyrics_get))
        .with_state(state);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .with_context(|| format!("invalid server bind address {host}:{port}"))?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind server at {addr}"))?;

    println!("lyricwave http api listening on http://{addr}");
    axum::serve(listener, app)
        .await
        .context("lyricwave http api failed")
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "service": "lyricwave",
    }))
}

async fn providers() -> Json<serde_json::Value> {
    Json(json!({
        "file_asr": asr_file_providers().into_iter().map(provider_json).collect::<Vec<_>>(),
        "translator": translator_providers().into_iter().map(provider_json).collect::<Vec<_>>()
    }))
}

async fn asr_file(
    State(state): State<AppState>,
    Json(request): Json<AsrFileRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    tokio::task::spawn_blocking(move || transcribe(request, state))
        .await
        .map_err(|err| ApiError::internal(format!("ASR task failed: {err}")))?
        .map(Json)
}

async fn lyrics_search(
    Query(query): Query<LyricsSearchQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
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

async fn lyrics_get(Path(id): Path<u64>) -> Result<Json<serde_json::Value>, ApiError> {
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

    Ok(json!({
        "audio": request.audio.display().to_string(),
        "asr_provider": asr.name(),
        "translator_provider": translator_provider,
        "target_lang": request.target_lang,
        "source_text": source_text,
        "translated_text": translated_text,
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

fn default_translator_provider() -> String {
    "passthrough".to_string()
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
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

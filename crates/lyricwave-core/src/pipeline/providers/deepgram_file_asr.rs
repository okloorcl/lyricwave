use std::path::Path;

use serde::Deserialize;

use crate::pipeline::AsrFileEngine;

pub struct DeepgramFileAsrProvider {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
}

#[derive(Deserialize)]
struct DeepgramResponse {
    results: DeepgramResults,
}

#[derive(Deserialize)]
struct DeepgramResults {
    channels: Vec<DeepgramChannel>,
}

#[derive(Deserialize)]
struct DeepgramChannel {
    alternatives: Vec<DeepgramAlternative>,
}

#[derive(Deserialize)]
struct DeepgramAlternative {
    transcript: String,
}

#[derive(Deserialize)]
struct DeepgramError {
    err_msg: Option<String>,
    message: Option<String>,
}

impl AsrFileEngine for DeepgramFileAsrProvider {
    fn name(&self) -> &'static str {
        "deepgram-asr"
    }

    fn transcribe_file(&self, input_audio: &Path) -> Result<String, String> {
        let bytes = std::fs::read(input_audio)
            .map_err(|err| format!("failed to read audio file for Deepgram ASR: {err}"))?;
        let endpoint = format!(
            "{}/v1/listen?model={}&smart_format=true",
            self.base_url.trim_end_matches('/'),
            self.model
        );
        let response = reqwest::blocking::Client::new()
            .post(endpoint)
            .header("Authorization", format!("Token {}", self.api_key))
            .header("Content-Type", content_type(input_audio))
            .body(bytes)
            .send()
            .map_err(|err| format!("Deepgram ASR request failed: {err}"))?;

        let status = response.status();
        let body = response
            .text()
            .map_err(|err| format!("failed to read Deepgram ASR response: {err}"))?;

        if !status.is_success() {
            let message = serde_json::from_str::<DeepgramError>(&body)
                .ok()
                .and_then(|body| body.err_msg.or(body.message))
                .unwrap_or(body);
            return Err(format!("Deepgram ASR failed with {status}: {message}"));
        }

        let transcript = serde_json::from_str::<DeepgramResponse>(&body)
            .map_err(|err| format!("failed to parse Deepgram ASR response: {err}; body={body}"))?
            .results
            .channels
            .first()
            .and_then(|channel| channel.alternatives.first())
            .map(|alternative| alternative.transcript.trim().to_string())
            .unwrap_or_default();

        if transcript.is_empty() {
            return Err("Deepgram ASR returned empty output".to_string());
        }

        Ok(transcript)
    }
}

fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("flac") => "audio/flac",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("webm") => "audio/webm",
        _ => "application/octet-stream",
    }
}

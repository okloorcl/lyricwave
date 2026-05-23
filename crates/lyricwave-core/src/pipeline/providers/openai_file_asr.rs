use std::path::Path;

use reqwest::blocking::multipart::{Form, Part};
use serde::Deserialize;

use crate::pipeline::AsrFileEngine;

pub struct OpenAiFileAsrProvider {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
}

#[derive(Deserialize)]
struct TranscriptionResponse {
    text: String,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: ErrorBody,
}

#[derive(Deserialize)]
struct ErrorBody {
    message: String,
}

impl AsrFileEngine for OpenAiFileAsrProvider {
    fn name(&self) -> &'static str {
        "openai-asr"
    }

    fn transcribe_file(&self, input_audio: &Path) -> Result<String, String> {
        let bytes = std::fs::read(input_audio)
            .map_err(|err| format!("failed to read audio file for OpenAI ASR: {err}"))?;
        let file_name = input_audio
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("audio.wav")
            .to_string();
        let file_part = Part::bytes(bytes).file_name(file_name);
        let form = Form::new()
            .part("file", file_part)
            .text("model", self.model.clone())
            .text("response_format", "json");

        let endpoint = format!(
            "{}/v1/audio/transcriptions",
            self.base_url.trim_end_matches('/')
        );
        let response = reqwest::blocking::Client::new()
            .post(endpoint)
            .bearer_auth(&self.api_key)
            .multipart(form)
            .send()
            .map_err(|err| format!("OpenAI ASR request failed: {err}"))?;

        let status = response.status();
        let body = response
            .text()
            .map_err(|err| format!("failed to read OpenAI ASR response: {err}"))?;

        if !status.is_success() {
            let message = serde_json::from_str::<ErrorResponse>(&body)
                .map(|body| body.error.message)
                .unwrap_or(body);
            return Err(format!("OpenAI ASR failed with {status}: {message}"));
        }

        let transcript = serde_json::from_str::<TranscriptionResponse>(&body)
            .map_err(|err| format!("failed to parse OpenAI ASR response: {err}; body={body}"))?
            .text
            .trim()
            .to_string();
        if transcript.is_empty() {
            return Err("OpenAI ASR returned empty output".to_string());
        }

        Ok(transcript)
    }
}

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct MusicIdentifyRequest {
    pub audio_path: PathBuf,
    pub api_key: String,
    pub fpcalc_bin: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MusicIdentifyReport {
    pub audio_path: PathBuf,
    pub duration: u32,
    pub results: Vec<AcoustIdResult>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AcoustIdResult {
    pub id: String,
    pub score: f32,
    #[serde(default)]
    pub recordings: Vec<MusicBrainzRecording>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct MusicBrainzRecording {
    pub id: String,
    pub title: Option<String>,
    pub duration: Option<u32>,
    #[serde(default)]
    pub artists: Vec<MusicBrainzArtistCredit>,
    #[serde(default)]
    pub releasegroups: Vec<MusicBrainzReleaseGroup>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MusicBrainzArtistCredit {
    pub id: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MusicBrainzReleaseGroup {
    pub id: Option<String>,
    pub title: Option<String>,
    #[serde(rename = "type")]
    pub release_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AcoustIdResponse {
    status: String,
    results: Option<Vec<AcoustIdResult>>,
    error: Option<AcoustIdErrorBody>,
}

#[derive(Debug, Deserialize)]
struct AcoustIdErrorBody {
    message: Option<String>,
}

#[derive(Debug)]
struct Fingerprint {
    duration: u32,
    fingerprint: String,
}

#[derive(Debug, Error)]
pub enum MusicIdentifyError {
    #[error("{0}")]
    Message(String),
}

pub fn identify_music(
    request: &MusicIdentifyRequest,
) -> Result<MusicIdentifyReport, MusicIdentifyError> {
    let fingerprint = fingerprint_audio(&request.audio_path, &request.fpcalc_bin)?;
    let response = reqwest::blocking::Client::new()
        .get("https://api.acoustid.org/v2/lookup")
        .query(&[
            ("client", request.api_key.as_str()),
            ("duration", &fingerprint.duration.to_string()),
            ("fingerprint", fingerprint.fingerprint.as_str()),
            ("meta", "recordings releasegroups compress"),
        ])
        .send()
        .map_err(|err| MusicIdentifyError::Message(format!("AcoustID lookup failed: {err}")))?;

    let status = response.status();
    let body = response.text().map_err(|err| {
        MusicIdentifyError::Message(format!("failed to read AcoustID response: {err}"))
    })?;

    if !status.is_success() {
        return Err(MusicIdentifyError::Message(format!(
            "AcoustID lookup failed with {status}: {body}"
        )));
    }

    let response = serde_json::from_str::<AcoustIdResponse>(&body).map_err(|err| {
        MusicIdentifyError::Message(format!("failed to parse AcoustID response: {err}"))
    })?;
    if response.status != "ok" {
        let message = response
            .error
            .and_then(|error| error.message)
            .unwrap_or_else(|| response.status);
        return Err(MusicIdentifyError::Message(format!(
            "AcoustID lookup returned error: {message}"
        )));
    }

    Ok(MusicIdentifyReport {
        audio_path: request.audio_path.clone(),
        duration: fingerprint.duration,
        results: response.results.unwrap_or_default(),
    })
}

fn fingerprint_audio(path: &Path, fpcalc_bin: &str) -> Result<Fingerprint, MusicIdentifyError> {
    let output = Command::new(fpcalc_bin)
        .arg("-json")
        .arg(path)
        .output()
        .map_err(|err| {
            MusicIdentifyError::Message(format!(
                "failed to run fpcalc; install Chromaprint/fpcalc or set --fpcalc-bin: {err}"
            ))
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(MusicIdentifyError::Message(if stderr.is_empty() {
            format!("fpcalc exited with status {}", output.status)
        } else {
            stderr
        }));
    }

    #[derive(Deserialize)]
    struct FpcalcJson {
        duration: f64,
        fingerprint: String,
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed = serde_json::from_str::<FpcalcJson>(&stdout).map_err(|err| {
        MusicIdentifyError::Message(format!("failed to parse fpcalc JSON: {err}"))
    })?;

    Ok(Fingerprint {
        duration: parsed.duration.round() as u32,
        fingerprint: parsed.fingerprint,
    })
}

use std::path::PathBuf;
use std::process::Command;

use thiserror::Error;

#[derive(Debug, Clone, Default)]
pub struct AudioMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub comment: Option<String>,
    pub lyrics: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AudioTagRequest {
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub metadata: AudioMetadata,
}

#[derive(Debug, Clone)]
pub struct AudioTagReport {
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub written_keys: Vec<String>,
}

#[derive(Debug, Error)]
pub enum AudioMetadataError {
    #[error("{0}")]
    Message(String),
}

pub fn write_metadata(request: &AudioTagRequest) -> Result<AudioTagReport, AudioMetadataError> {
    let mut command = Command::new("ffmpeg");
    command
        .arg("-y")
        .arg("-i")
        .arg(&request.input_path)
        .arg("-map_metadata")
        .arg("0")
        .arg("-c")
        .arg("copy");

    let mut written_keys = Vec::new();
    push_metadata(
        &mut command,
        &mut written_keys,
        "title",
        &request.metadata.title,
    );
    push_metadata(
        &mut command,
        &mut written_keys,
        "artist",
        &request.metadata.artist,
    );
    push_metadata(
        &mut command,
        &mut written_keys,
        "album",
        &request.metadata.album,
    );
    push_metadata(
        &mut command,
        &mut written_keys,
        "comment",
        &request.metadata.comment,
    );
    push_metadata(
        &mut command,
        &mut written_keys,
        "lyrics",
        &request.metadata.lyrics,
    );

    if written_keys.is_empty() {
        return Err(AudioMetadataError::Message(
            "no metadata fields were provided".to_string(),
        ));
    }

    let output = command.arg(&request.output_path).output().map_err(|err| {
        AudioMetadataError::Message(format!(
            "failed to start ffmpeg metadata writer; install ffmpeg or set PATH correctly: {err}"
        ))
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AudioMetadataError::Message(if stderr.is_empty() {
            format!(
                "ffmpeg metadata writer exited with status {}",
                output.status
            )
        } else {
            stderr
        }));
    }

    Ok(AudioTagReport {
        input_path: request.input_path.clone(),
        output_path: request.output_path.clone(),
        written_keys,
    })
}

fn push_metadata(
    command: &mut Command,
    written_keys: &mut Vec<String>,
    key: &str,
    value: &Option<String>,
) {
    if let Some(value) = value {
        if !value.trim().is_empty() {
            command.arg("-metadata").arg(format!("{key}={value}"));
            written_keys.push(key.to_string());
        }
    }
}

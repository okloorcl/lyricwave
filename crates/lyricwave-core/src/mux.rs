use std::path::PathBuf;
use std::process::Command;

use thiserror::Error;

#[derive(Debug, Clone, Copy)]
pub enum MuxContainer {
    Mp4,
    Mkv,
}

impl MuxContainer {
    pub fn from_output_path(path: &std::path::Path) -> Self {
        match path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("mkv") => Self::Mkv,
            _ => Self::Mp4,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MuxRequest {
    pub audio_path: Option<PathBuf>,
    pub visual_path: Option<PathBuf>,
    pub output_path: PathBuf,
    pub container: MuxContainer,
}

#[derive(Debug, Clone)]
pub struct MuxReport {
    pub output_path: PathBuf,
    pub container: MuxContainer,
}

#[derive(Debug, Error)]
pub enum MuxError {
    #[error("{0}")]
    Message(String),

    #[error("feature not yet implemented: {feature}")]
    NotImplemented { feature: &'static str },
}

pub trait Muxer: Send + Sync {
    fn mux(&self, request: &MuxRequest) -> Result<MuxReport, MuxError>;
}

#[derive(Default)]
pub struct NativeMuxer;

impl Muxer for NativeMuxer {
    fn mux(&self, request: &MuxRequest) -> Result<MuxReport, MuxError> {
        if request.audio_path.is_none() && request.visual_path.is_none() {
            return Err(MuxError::Message(
                "mux requires at least one input file".to_string(),
            ));
        }

        let mut command = Command::new("ffmpeg");
        command.arg("-y");

        let mut input_index = 0;
        let mut visual_index = None;
        let mut audio_index = None;

        if let Some(path) = &request.visual_path {
            command.arg("-i").arg(path);
            visual_index = Some(input_index);
            input_index += 1;
        }

        if let Some(path) = &request.audio_path {
            command.arg("-i").arg(path);
            audio_index = Some(input_index);
        }

        if let Some(index) = visual_index {
            command.arg("-map").arg(format!("{index}:v:0"));
            command.arg("-c:v").arg("copy");
        }

        if let Some(index) = audio_index {
            command.arg("-map").arg(format!("{index}:a:0"));
            command.arg("-c:a").arg("aac");
        }

        if visual_index.is_some() && audio_index.is_some() {
            command.arg("-shortest");
        }

        match request.container {
            MuxContainer::Mp4 => {
                command.arg("-movflags").arg("+faststart");
            }
            MuxContainer::Mkv => {}
        }

        let output = command.arg(&request.output_path).output().map_err(|err| {
            MuxError::Message(format!(
                "failed to start ffmpeg; install ffmpeg or set PATH correctly: {err}"
            ))
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(MuxError::Message(if stderr.is_empty() {
                format!("ffmpeg exited with status {}", output.status)
            } else {
                stderr
            }));
        }

        Ok(MuxReport {
            output_path: request.output_path.clone(),
            container: request.container,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_mkv_container_from_extension() {
        assert!(matches!(
            MuxContainer::from_output_path(std::path::Path::new("out.mkv")),
            MuxContainer::Mkv
        ));
    }

    #[test]
    fn defaults_to_mp4_container() {
        assert!(matches!(
            MuxContainer::from_output_path(std::path::Path::new("out.video")),
            MuxContainer::Mp4
        ));
    }
}

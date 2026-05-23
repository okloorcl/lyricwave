use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use lyricwave_core::mux::{MuxContainer, MuxRequest, Muxer, NativeMuxer};

use crate::cli::SubtitleMuxModeArg;

pub fn convert(
    ffmpeg_bin: String,
    input: PathBuf,
    out: PathBuf,
    video_codec: String,
    audio_codec: String,
) -> Result<()> {
    let mut command = Command::new(ffmpeg_bin);
    command
        .arg("-y")
        .arg("-i")
        .arg(&input)
        .arg("-c:v")
        .arg(video_codec)
        .arg("-c:a")
        .arg(audio_codec)
        .arg(&out);
    run_ffmpeg(command, "convert media")?;
    println!("media_file: {}", out.display());
    Ok(())
}

pub fn mux(audio: Option<PathBuf>, visual: Option<PathBuf>, out: PathBuf) -> Result<()> {
    let report = NativeMuxer
        .mux(&MuxRequest {
            audio_path: audio,
            visual_path: visual,
            container: MuxContainer::from_output_path(&out),
            output_path: out,
        })
        .map_err(anyhow::Error::msg)?;
    println!("media_file: {}", report.output_path.display());
    Ok(())
}

pub fn subtitles(
    ffmpeg_bin: String,
    input: PathBuf,
    subtitles: PathBuf,
    out: PathBuf,
    mode: SubtitleMuxModeArg,
    burn_video_codec: String,
    audio_codec: String,
) -> Result<()> {
    match mode {
        SubtitleMuxModeArg::Soft => soft_subtitles(ffmpeg_bin, input, subtitles, out),
        SubtitleMuxModeArg::Burn => burn_subtitles(
            ffmpeg_bin,
            input,
            subtitles,
            out,
            burn_video_codec,
            audio_codec,
        ),
    }
}

fn soft_subtitles(
    ffmpeg_bin: String,
    input: PathBuf,
    subtitles: PathBuf,
    out: PathBuf,
) -> Result<()> {
    let subtitle_codec = if is_mp4_output(&out) {
        "mov_text"
    } else {
        "copy"
    };
    let mut command = Command::new(ffmpeg_bin);
    command
        .arg("-y")
        .arg("-i")
        .arg(&input)
        .arg("-i")
        .arg(&subtitles)
        .arg("-map")
        .arg("0")
        .arg("-map")
        .arg("1")
        .arg("-c")
        .arg("copy")
        .arg("-c:s")
        .arg(subtitle_codec)
        .arg(&out);
    run_ffmpeg(command, "add soft subtitles")?;
    println!("media_file: {}", out.display());
    Ok(())
}

fn burn_subtitles(
    ffmpeg_bin: String,
    input: PathBuf,
    subtitles: PathBuf,
    out: PathBuf,
    video_codec: String,
    audio_codec: String,
) -> Result<()> {
    let mut command = Command::new(ffmpeg_bin);
    command
        .arg("-y")
        .arg("-i")
        .arg(&input)
        .arg("-vf")
        .arg(format!(
            "subtitles={}",
            escape_subtitles_filter_path(&subtitles)
        ))
        .arg("-c:v")
        .arg(video_codec)
        .arg("-c:a")
        .arg(audio_codec)
        .arg(&out);
    run_ffmpeg(command, "burn subtitles")?;
    println!("media_file: {}", out.display());
    Ok(())
}

fn run_ffmpeg(mut command: Command, action: &str) -> Result<()> {
    let output = command
        .output()
        .with_context(|| format!("failed to start ffmpeg to {action}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(anyhow::anyhow!(if stderr.is_empty() {
            format!("ffmpeg failed to {action} with status {}", output.status)
        } else {
            stderr
        }));
    }
    Ok(())
}

fn is_mp4_output(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("mp4") | Some("m4v") | Some("mov")
    )
}

fn escape_subtitles_filter_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "\\\\")
        .replace(':', "\\:")
        .replace('\'', "\\'")
}

use std::path::PathBuf;

use anyhow::{Context, Result};
use lyricwave_core::audio_metadata::{AudioMetadata, AudioTagRequest, write_metadata};
use lyricwave_core::audio_processing::{AudioProcessRequest, process_wav};
use serde_json::json;

pub fn process(
    input: PathBuf,
    out: PathBuf,
    normalize: bool,
    target_dbfs: f32,
    trim_silence: bool,
    silence_threshold_dbfs: f32,
    padding_ms: u32,
) -> Result<()> {
    let report = process_wav(&AudioProcessRequest {
        input_path: input,
        output_path: out,
        normalize,
        target_peak_dbfs: target_dbfs,
        trim_silence,
        silence_threshold_dbfs,
        padding_ms,
    })
    .with_context(|| "failed to process audio")?;

    let output = json!({
        "input_file": report.input_path.display().to_string(),
        "output_file": report.output_path.display().to_string(),
        "input_samples": report.input_samples,
        "output_samples": report.output_samples,
        "sample_rate": report.sample_rate,
        "channels": report.channels,
        "peak_before": report.peak_before,
        "peak_after": report.peak_after,
        "trimmed_start_samples": report.trimmed_start_samples,
        "trimmed_end_samples": report.trimmed_end_samples
    });
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}

pub fn tag(
    input: PathBuf,
    out: PathBuf,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    comment: Option<String>,
    lyrics_file: Option<PathBuf>,
) -> Result<()> {
    let lyrics = match lyrics_file {
        Some(path) => Some(
            std::fs::read_to_string(&path)
                .with_context(|| format!("failed to read lyrics file {}", path.display()))?,
        ),
        None => None,
    };
    let report = write_metadata(&AudioTagRequest {
        input_path: input,
        output_path: out,
        metadata: AudioMetadata {
            title,
            artist,
            album,
            comment,
            lyrics,
        },
    })
    .map_err(anyhow::Error::msg)?;

    let output = json!({
        "input_file": report.input_path.display().to_string(),
        "output_file": report.output_path.display().to_string(),
        "written_keys": report.written_keys
    });
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}

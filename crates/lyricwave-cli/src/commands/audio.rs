use std::path::PathBuf;

use anyhow::{Context, Result};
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

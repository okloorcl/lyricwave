use std::path::{Path, PathBuf};

use thiserror::Error;

#[derive(Debug, Clone)]
pub struct AudioProcessRequest {
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub normalize: bool,
    pub target_peak_dbfs: f32,
    pub trim_silence: bool,
    pub silence_threshold_dbfs: f32,
    pub padding_ms: u32,
}

#[derive(Debug, Clone)]
pub struct AudioProcessReport {
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub input_samples: usize,
    pub output_samples: usize,
    pub sample_rate: u32,
    pub channels: u16,
    pub peak_before: f32,
    pub peak_after: f32,
    pub trimmed_start_samples: usize,
    pub trimmed_end_samples: usize,
}

#[derive(Debug, Error)]
pub enum AudioProcessError {
    #[error("{0}")]
    Message(String),
}

pub fn process_wav(request: &AudioProcessRequest) -> Result<AudioProcessReport, AudioProcessError> {
    let (spec, mut samples) = read_wav_as_f32(&request.input_path)?;
    if samples.is_empty() {
        return Err(AudioProcessError::Message(
            "input wav contains no samples".to_string(),
        ));
    }

    let input_samples = samples.len();
    let peak_before = peak(&samples);
    let mut trimmed_start_samples = 0;
    let mut trimmed_end_samples = 0;

    if request.trim_silence {
        let padding_samples = ms_to_samples(request.padding_ms, spec.sample_rate, spec.channels);
        let threshold = dbfs_to_linear(request.silence_threshold_dbfs);
        let range = active_range(&samples, threshold, padding_samples);
        trimmed_start_samples = range.start;
        trimmed_end_samples = input_samples.saturating_sub(range.end);
        samples = samples[range.start..range.end].to_vec();
    }

    if request.normalize {
        normalize_peak(&mut samples, request.target_peak_dbfs);
    }

    let peak_after = peak(&samples);
    write_wav_i16(
        &request.output_path,
        spec.sample_rate,
        spec.channels,
        &samples,
    )?;

    Ok(AudioProcessReport {
        input_path: request.input_path.clone(),
        output_path: request.output_path.clone(),
        input_samples,
        output_samples: samples.len(),
        sample_rate: spec.sample_rate,
        channels: spec.channels,
        peak_before,
        peak_after,
        trimmed_start_samples,
        trimmed_end_samples,
    })
}

fn read_wav_as_f32(path: &Path) -> Result<(hound::WavSpec, Vec<f32>), AudioProcessError> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|err| AudioProcessError::Message(format!("failed to open wav file: {err}")))?;
    let spec = reader.spec();

    let samples = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|sample| {
                sample.map_err(|err| {
                    AudioProcessError::Message(format!("failed to read float wav sample: {err}"))
                })
            })
            .collect::<Result<Vec<_>, _>>()?,
        hound::SampleFormat::Int => match spec.bits_per_sample {
            0..=8 => reader
                .samples::<i8>()
                .map(|sample| {
                    sample
                        .map(|value| value as f32 / i8::MAX as f32)
                        .map_err(|err| {
                            AudioProcessError::Message(format!(
                                "failed to read 8-bit wav sample: {err}"
                            ))
                        })
                })
                .collect::<Result<Vec<_>, _>>()?,
            9..=16 => reader
                .samples::<i16>()
                .map(|sample| {
                    sample
                        .map(|value| value as f32 / i16::MAX as f32)
                        .map_err(|err| {
                            AudioProcessError::Message(format!(
                                "failed to read 16-bit wav sample: {err}"
                            ))
                        })
                })
                .collect::<Result<Vec<_>, _>>()?,
            17..=32 => reader
                .samples::<i32>()
                .map(|sample| {
                    sample
                        .map(|value| value as f32 / max_signed_value(spec.bits_per_sample) as f32)
                        .map_err(|err| {
                            AudioProcessError::Message(format!(
                                "failed to read 32-bit wav sample: {err}"
                            ))
                        })
                })
                .collect::<Result<Vec<_>, _>>()?,
            bits => {
                return Err(AudioProcessError::Message(format!(
                    "unsupported wav bit depth: {bits}"
                )));
            }
        },
    };

    Ok((spec, samples))
}

fn write_wav_i16(
    path: &Path,
    sample_rate: u32,
    channels: u16,
    samples: &[f32],
) -> Result<(), AudioProcessError> {
    let spec = hound::WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)
        .map_err(|err| AudioProcessError::Message(format!("failed to create wav file: {err}")))?;
    for sample in samples {
        writer
            .write_sample(f32_to_i16(*sample))
            .map_err(|err| AudioProcessError::Message(format!("failed to write wav: {err}")))?;
    }
    writer
        .finalize()
        .map_err(|err| AudioProcessError::Message(format!("failed to finalize wav: {err}")))?;
    Ok(())
}

fn normalize_peak(samples: &mut [f32], target_peak_dbfs: f32) {
    let current_peak = peak(samples);
    if current_peak <= f32::EPSILON {
        return;
    }
    let target_peak = dbfs_to_linear(target_peak_dbfs);
    let gain = target_peak / current_peak;
    for sample in samples {
        *sample = (*sample * gain).clamp(-1.0, 1.0);
    }
}

fn active_range(samples: &[f32], threshold: f32, padding_samples: usize) -> std::ops::Range<usize> {
    let start = samples.iter().position(|sample| sample.abs() >= threshold);
    let end = samples.iter().rposition(|sample| sample.abs() >= threshold);

    match (start, end) {
        (Some(start), Some(end)) => {
            let padded_start = start.saturating_sub(padding_samples);
            let padded_end = (end + 1 + padding_samples).min(samples.len());
            padded_start..padded_end
        }
        _ => 0..samples.len(),
    }
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .map(|sample| sample.abs())
        .fold(0.0, f32::max)
}

fn dbfs_to_linear(dbfs: f32) -> f32 {
    10.0_f32.powf(dbfs / 20.0)
}

fn ms_to_samples(ms: u32, sample_rate: u32, channels: u16) -> usize {
    ((ms as u64 * sample_rate as u64 * channels as u64) / 1000) as usize
}

fn max_signed_value(bits_per_sample: u16) -> i32 {
    (1_i64 << (bits_per_sample - 1)).saturating_sub(1) as i32
}

fn f32_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_leading_and_trailing_silence_with_padding() {
        let samples = vec![0.0, 0.0, 0.2, 0.4, 0.0, 0.0, 0.3, 0.0, 0.0];
        assert_eq!(active_range(&samples, 0.1, 1), 1..8);
    }

    #[test]
    fn keeps_all_samples_when_everything_is_silent() {
        let samples = vec![0.0, 0.0, 0.0];
        assert_eq!(active_range(&samples, 0.1, 1), 0..3);
    }

    #[test]
    fn normalizes_peak_to_target_dbfs() {
        let mut samples = vec![0.0, 0.25, -0.5];
        normalize_peak(&mut samples, -6.0);
        assert!((peak(&samples) - dbfs_to_linear(-6.0)).abs() < 0.001);
    }
}

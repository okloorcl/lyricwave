use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use lyricwave_core::audio::{
    AudioBackend, CaptureFormat, CaptureReport, CaptureRequest, CaptureScope, CaptureTarget,
    ProcessSelector,
};

#[allow(clippy::too_many_arguments)]
pub fn system(
    backend: &dyn AudioBackend,
    out: Option<PathBuf>,
    stdout: bool,
    seconds: Option<u32>,
    sample_rate: Option<u32>,
    channels: Option<u16>,
    format: CaptureFormat,
    input_device: Option<String>,
    prefer_loopback: bool,
) -> Result<CaptureReport> {
    let stop_flag = if seconds.is_none() {
        let flag = Arc::new(AtomicBool::new(false));

        let enter_flag = Arc::clone(&flag);
        thread::spawn(move || {
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            enter_flag.store(true, Ordering::Relaxed);
        });

        let ctrlc_flag = Arc::clone(&flag);
        let _ = ctrlc::set_handler(move || {
            ctrlc_flag.store(true, Ordering::Relaxed);
        });

        eprintln!("recording... press Enter (or Ctrl+C) to stop");
        Some(flag)
    } else {
        None
    };

    let requested_out = out.clone();
    let capture_out = match (&requested_out, stdout, format) {
        (Some(path), false, CaptureFormat::Wav) => Some(path.clone()),
        (Some(path), false, _) => Some(temp_wav_path(path)),
        _ => None,
    };
    let target = if stdout {
        CaptureTarget::StdoutPcm
    } else {
        let path = capture_out
            .clone()
            .ok_or_else(|| anyhow::anyhow!("--out is required when --stdout is not set"))?;
        CaptureTarget::File(path)
    };

    let request = CaptureRequest {
        scope: CaptureScope::System,
        target,
        duration_secs: seconds,
        sample_rate,
        channels,
        format: backend_system_format(stdout),
        input_device_hint: input_device,
        prefer_loopback,
        stop_flag,
    };
    let report = backend.capture_blocking(&request)?;
    if !stdout
        && !matches!(format, CaptureFormat::Wav)
        && let (Some(capture_path), Some(output_path)) = (capture_out, requested_out)
    {
        transcode_wav_file(&capture_path, &output_path, format)?;
        let _ = std::fs::remove_file(capture_path);
    }
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
pub fn app(
    backend: &dyn AudioBackend,
    out: PathBuf,
    seconds: Option<u32>,
    sample_rate: Option<u32>,
    channels: Option<u16>,
    format: CaptureFormat,
    pids: Vec<u32>,
    names: Vec<String>,
) -> Result<CaptureReport> {
    let capture_out = if matches!(format, CaptureFormat::Wav) {
        out.clone()
    } else {
        temp_wav_path(&out)
    };
    let mut selectors = Vec::new();
    selectors.extend(pids.into_iter().map(ProcessSelector::Pid));
    selectors.extend(names.into_iter().map(ProcessSelector::NameContains));

    if selectors.is_empty() {
        return Err(anyhow::anyhow!(
            "capture app requires at least one selector: --pid or --name"
        ));
    }

    let stop_flag = if seconds.is_none() {
        let flag = Arc::new(AtomicBool::new(false));

        let enter_flag = Arc::clone(&flag);
        thread::spawn(move || {
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            enter_flag.store(true, Ordering::Relaxed);
        });

        let ctrlc_flag = Arc::clone(&flag);
        let _ = ctrlc::set_handler(move || {
            ctrlc_flag.store(true, Ordering::Relaxed);
        });

        eprintln!("recording selected app audio... press Enter (or Ctrl+C) to stop");
        Some(flag)
    } else {
        None
    };

    let request = CaptureRequest {
        scope: CaptureScope::Processes(selectors),
        target: CaptureTarget::File(capture_out.clone()),
        duration_secs: seconds,
        sample_rate,
        channels,
        format: CaptureFormat::Wav,
        input_device_hint: None,
        prefer_loopback: false,
        stop_flag,
    };

    let report = backend.capture_blocking(&request)?;
    if !matches!(format, CaptureFormat::Wav) {
        transcode_wav_file(&capture_out, &out, format)?;
        let _ = std::fs::remove_file(&capture_out);
    }
    Ok(report)
}

pub fn apps_list(backend: &dyn AudioBackend) -> Result<()> {
    let apps = backend.list_active_audio_processes()?;
    if apps.is_empty() {
        println!("no active audio processes detected");
        return Ok(());
    }

    for app in apps {
        println!("- {}", app);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn apps_split(
    backend: &dyn AudioBackend,
    out_dir: PathBuf,
    seconds: u32,
    sample_rate: Option<u32>,
    channels: Option<u16>,
    format: CaptureFormat,
    pids: Vec<u32>,
    names: Vec<String>,
    all_active: bool,
    mix_out: Option<PathBuf>,
) -> Result<()> {
    std::fs::create_dir_all(&out_dir)?;
    let active = backend.list_active_audio_processes()?;
    let selected = select_processes(&active, pids, names, all_active)?;

    if selected.is_empty() {
        return Err(anyhow::anyhow!(
            "no target processes selected; use --all-active or --pid/--name"
        ));
    }

    let mut split_files = Vec::new();
    let mut temp_files = Vec::new();
    for (pid, name) in selected {
        let file_name = format!(
            "{}-{}.{}",
            sanitize_name(&name),
            pid,
            format_extension(format)
        );
        let file_path = out_dir.join(file_name);
        let capture_path = if matches!(format, CaptureFormat::Wav) {
            file_path.clone()
        } else {
            let temp_path = temp_wav_path(&file_path);
            temp_files.push(temp_path.clone());
            temp_path
        };

        let report = app(
            backend,
            capture_path.clone(),
            Some(seconds),
            sample_rate,
            channels,
            CaptureFormat::Wav,
            vec![pid],
            vec![],
        )?;
        if !matches!(format, CaptureFormat::Wav) {
            transcode_wav_file(&capture_path, &file_path, format)?;
        }
        println!(
            "- saved {} ({} samples @ {}Hz {}ch)",
            file_path.display(),
            report.captured_samples,
            report.sample_rate,
            report.channels
        );
        split_files.push(capture_path);
    }

    if let Some(mix_path) = mix_out {
        mix_wav_files(&split_files, &mix_path)?;
        println!("- mixed file {}", mix_path.display());
    }
    for path in temp_files {
        let _ = std::fs::remove_file(path);
    }

    Ok(())
}

fn select_processes(
    active: &[lyricwave_core::audio::ActiveAudioProcessInfo],
    pids: Vec<u32>,
    names: Vec<String>,
    all_active: bool,
) -> Result<Vec<(u32, String)>> {
    let mut selected = BTreeMap::<u32, String>::new();

    if all_active {
        for app in active {
            selected.insert(app.pid, app.name.clone());
        }
    }

    for pid in pids {
        if let Some(app) = active.iter().find(|a| a.pid == pid) {
            selected.insert(pid, app.name.clone());
        } else {
            selected.insert(pid, format!("pid-{pid}"));
        }
    }

    let lowered_queries: Vec<String> = names.into_iter().map(|n| n.to_lowercase()).collect();
    for app in active {
        let lowered = app.name.to_lowercase();
        if lowered_queries.iter().any(|q| lowered.contains(q)) {
            selected.insert(app.pid, app.name.clone());
        }
    }

    Ok(selected.into_iter().collect())
}

fn sanitize_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "app".to_string()
    } else {
        trimmed.to_string()
    }
}

fn mix_wav_files(inputs: &[PathBuf], out: &Path) -> Result<()> {
    if inputs.is_empty() {
        return Err(anyhow::anyhow!("no split wav files to mix"));
    }

    let mut spec: Option<hound::WavSpec> = None;
    let mut tracks = Vec::<Vec<i16>>::new();
    for path in inputs {
        let mut r = hound::WavReader::open(path)
            .map_err(|e| anyhow::anyhow!("open wav {} failed: {e}", path.display()))?;
        let rs = r.spec();
        if let Some(s) = spec {
            if rs.sample_rate != s.sample_rate || rs.channels != s.channels {
                return Err(anyhow::anyhow!(
                    "split wav formats differ; cannot mix safely"
                ));
            }
        } else {
            spec = Some(rs);
        }

        let mut buf = Vec::with_capacity(r.duration() as usize);
        for sample in r.samples::<i16>() {
            buf.push(sample.unwrap_or(0));
        }
        tracks.push(buf);
    }
    let spec = spec.ok_or_else(|| anyhow::anyhow!("failed to read wav spec from split files"))?;
    let samples_per_file = tracks.iter().map(Vec::len).max().unwrap_or(0);

    let mut writer = hound::WavWriter::create(out, spec)?;
    for idx in 0..samples_per_file {
        let mut sum = 0f32;
        let mut count = 0f32;
        for t in &tracks {
            if idx < t.len() {
                sum += t[idx] as f32 / i16::MAX as f32;
                count += 1.0;
            }
        }
        let mixed = if count > 0.0 { sum / count } else { 0.0 };
        let s = (mixed.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        writer.write_sample(s)?;
    }
    writer.finalize()?;
    Ok(())
}

fn transcode_wav_file(input: &Path, out: &Path, format: CaptureFormat) -> Result<()> {
    let mut command = Command::new("ffmpeg");
    command.arg("-y").arg("-i").arg(input);
    match format {
        CaptureFormat::Wav => return Ok(()),
        CaptureFormat::Flac => {
            command.args(["-f", "flac"]);
        }
        CaptureFormat::PcmS16Le => {
            command.args(["-f", "s16le", "-acodec", "pcm_s16le"]);
        }
    }
    let output = command.arg(out).output().map_err(|err| {
        anyhow::anyhow!("failed to start ffmpeg audio transcode; install ffmpeg first: {err}")
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(anyhow::anyhow!(if stderr.is_empty() {
            format!(
                "ffmpeg audio transcode exited with status {}",
                output.status
            )
        } else {
            stderr
        }));
    }
    Ok(())
}

fn format_extension(format: CaptureFormat) -> &'static str {
    match format {
        CaptureFormat::Wav => "wav",
        CaptureFormat::Flac => "flac",
        CaptureFormat::PcmS16Le => "pcm",
    }
}

fn temp_wav_path(path: &Path) -> PathBuf {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("capture");
    path.with_file_name(format!("{file_name}.{ms}.lyricwave-tmp.wav"))
}

fn backend_system_format(stdout: bool) -> CaptureFormat {
    if stdout {
        CaptureFormat::PcmS16Le
    } else {
        CaptureFormat::Wav
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_extensions_match_capture_formats() {
        assert_eq!(format_extension(CaptureFormat::Wav), "wav");
        assert_eq!(format_extension(CaptureFormat::Flac), "flac");
        assert_eq!(format_extension(CaptureFormat::PcmS16Le), "pcm");
    }

    #[test]
    fn system_capture_uses_streamable_backend_format() {
        assert!(matches!(backend_system_format(false), CaptureFormat::Wav));
        assert!(matches!(
            backend_system_format(true),
            CaptureFormat::PcmS16Le
        ));
    }
}

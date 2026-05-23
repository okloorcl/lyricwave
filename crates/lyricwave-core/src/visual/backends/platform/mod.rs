#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::visual::{
    ActiveVisualProcessInfo, DisplayInfo, VisualCaptureReport, VisualCaptureRequest, VisualError,
    VisualScope, VisualTarget,
};

#[cfg(target_os = "linux")]
pub fn capability_note() -> &'static str {
    linux::capability_note()
}
#[cfg(target_os = "macos")]
pub fn capability_note() -> &'static str {
    macos::capability_note()
}
#[cfg(target_os = "windows")]
pub fn capability_note() -> &'static str {
    windows::capability_note()
}
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn capability_note() -> &'static str {
    unsupported::capability_note()
}

#[cfg(target_os = "linux")]
pub fn list_displays() -> Result<Vec<DisplayInfo>, VisualError> {
    linux::list_displays()
}
#[cfg(target_os = "macos")]
pub fn list_displays() -> Result<Vec<DisplayInfo>, VisualError> {
    macos::list_displays()
}
#[cfg(target_os = "windows")]
pub fn list_displays() -> Result<Vec<DisplayInfo>, VisualError> {
    windows::list_displays()
}
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn list_displays() -> Result<Vec<DisplayInfo>, VisualError> {
    unsupported::list_displays()
}

#[cfg(target_os = "linux")]
pub fn list_active_visual_processes() -> Result<Vec<ActiveVisualProcessInfo>, VisualError> {
    linux::list_active_visual_processes()
}
#[cfg(target_os = "macos")]
pub fn list_active_visual_processes() -> Result<Vec<ActiveVisualProcessInfo>, VisualError> {
    macos::list_active_visual_processes()
}
#[cfg(target_os = "windows")]
pub fn list_active_visual_processes() -> Result<Vec<ActiveVisualProcessInfo>, VisualError> {
    windows::list_active_visual_processes()
}
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn list_active_visual_processes() -> Result<Vec<ActiveVisualProcessInfo>, VisualError> {
    unsupported::list_active_visual_processes()
}

#[cfg(target_os = "linux")]
pub fn capture_display(request: &VisualCaptureRequest) -> Result<VisualCaptureReport, VisualError> {
    linux::capture_display(request)
}
#[cfg(target_os = "macos")]
pub fn capture_display(request: &VisualCaptureRequest) -> Result<VisualCaptureReport, VisualError> {
    macos::capture_display(request)
}
#[cfg(target_os = "windows")]
pub fn capture_display(request: &VisualCaptureRequest) -> Result<VisualCaptureReport, VisualError> {
    windows::capture_display(request)
}
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn capture_display(request: &VisualCaptureRequest) -> Result<VisualCaptureReport, VisualError> {
    unsupported::capture_display(request)
}

enum FfmpegScreenInput {
    #[cfg(target_os = "macos")]
    AvFoundation,
    #[cfg(target_os = "linux")]
    X11Grab,
    #[cfg(target_os = "windows")]
    GdiGrab,
}

fn capture_display_with_ffmpeg(
    request: &VisualCaptureRequest,
    input: FfmpegScreenInput,
    selected_display: DisplayInfo,
) -> Result<VisualCaptureReport, VisualError> {
    let VisualTarget::File(output_path) = &request.target;
    let fps = request.fps.unwrap_or(30);
    let started_at_ms = now_ms();
    let matched_processes = matched_processes_for_scope(&request.scope);
    let backend_note = if matched_processes.is_empty() {
        "ffmpeg screen capture".to_string()
    } else {
        "ffmpeg display fallback for selected app visual capture".to_string()
    };

    let mut command = Command::new("ffmpeg");
    command.arg("-y");
    match input {
        #[cfg(target_os = "macos")]
        FfmpegScreenInput::AvFoundation => {
            let input = request.display_hint.clone().unwrap_or_else(|| {
                avfoundation_screen_input().unwrap_or_else(|| "1:none".to_string())
            });
            command
                .args(["-f", "avfoundation", "-capture_cursor", "1", "-framerate"])
                .arg(fps.to_string())
                .arg("-i")
                .arg(input);
        }
        #[cfg(target_os = "linux")]
        FfmpegScreenInput::X11Grab => {
            let input = request
                .display_hint
                .clone()
                .or_else(|| {
                    std::env::var("DISPLAY")
                        .ok()
                        .map(|display| format!("{display}.0"))
                })
                .unwrap_or_else(|| ":0.0".to_string());
            command
                .args(["-f", "x11grab", "-framerate"])
                .arg(fps.to_string())
                .arg("-i")
                .arg(input);
        }
        #[cfg(target_os = "windows")]
        FfmpegScreenInput::GdiGrab => {
            let input = request
                .display_hint
                .clone()
                .unwrap_or_else(|| "desktop".to_string());
            command
                .args(["-f", "gdigrab", "-framerate"])
                .arg(fps.to_string())
                .arg("-i")
                .arg(input);
        }
    }

    if let Some(seconds) = request.duration_secs {
        command.arg("-t").arg(seconds.to_string());
    }
    command
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-vf",
            "format=yuv420p",
        ])
        .arg(output_path)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = command.spawn().map_err(|err| {
        VisualError::Message(format!(
            "failed to start ffmpeg screen capture; install ffmpeg or set PATH correctly: {err}"
        ))
    })?;

    let output = if let Some(seconds) = request.duration_secs {
        let deadline = Instant::now() + Duration::from_secs(seconds as u64 + 3);
        loop {
            if child
                .try_wait()
                .map_err(|err| VisualError::Message(format!("failed to poll ffmpeg: {err}")))?
                .is_some()
            {
                break child.wait_with_output();
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let output = child.wait_with_output().map_err(|err| {
                    VisualError::Message(format!("failed waiting for ffmpeg after timeout: {err}"))
                })?;
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(VisualError::Message(if stderr.is_empty() {
                    format!("ffmpeg screen capture timed out after {seconds}s")
                } else {
                    format!("ffmpeg screen capture timed out after {seconds}s: {stderr}")
                }));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    } else if let Some(stop_flag) = &request.stop_flag {
        while !stop_flag.load(Ordering::Relaxed) {
            if let Some(status) = child
                .try_wait()
                .map_err(|err| VisualError::Message(format!("failed to poll ffmpeg: {err}")))?
            {
                let ended_at_ms = now_ms();
                return if status.success() {
                    Ok(report(
                        selected_display,
                        output_path.clone(),
                        fps,
                        started_at_ms,
                        ended_at_ms,
                        backend_note.clone(),
                        matched_processes.clone(),
                    ))
                } else {
                    Err(VisualError::Message(format!(
                        "ffmpeg exited early with status {status}"
                    )))
                };
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        child.wait_with_output()
    } else {
        let _ = child.kill();
        return Err(VisualError::Message(
            "manual visual capture requires stop flag when duration is not set".to_string(),
        ));
    }
    .map_err(|err| VisualError::Message(format!("failed waiting for ffmpeg: {err}")))?;

    let ended_at_ms = now_ms();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(VisualError::Message(if stderr.is_empty() {
            format!("ffmpeg exited with status {}", output.status)
        } else {
            stderr
        }));
    }

    Ok(report(
        selected_display,
        output_path.clone(),
        fps,
        started_at_ms,
        ended_at_ms,
        backend_note,
        matched_processes,
    ))
}

fn report(
    selected_display: DisplayInfo,
    output_path: std::path::PathBuf,
    fps: u32,
    started_at_ms: u64,
    ended_at_ms: u64,
    backend_note: String,
    matched_processes: Vec<String>,
) -> VisualCaptureReport {
    let elapsed_ms = ended_at_ms.saturating_sub(started_at_ms);
    VisualCaptureReport {
        frames_captured: ((elapsed_ms as f64 / 1000.0) * fps as f64).round() as usize,
        fps,
        started_at_ms,
        ended_at_ms,
        selected_display,
        output_path,
        backend_note,
        matched_processes,
    }
}

fn matched_processes_for_scope(scope: &VisualScope) -> Vec<String> {
    match scope {
        VisualScope::System => Vec::new(),
        VisualScope::Processes(selectors) => selectors.iter().map(ToString::to_string).collect(),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn list_processes_from_ps() -> Result<Vec<ActiveVisualProcessInfo>, VisualError> {
    let output = Command::new("ps")
        .args(["-axo", "pid=,comm="])
        .output()
        .map_err(|err| VisualError::Message(format!("failed to list processes with ps: {err}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(VisualError::Message(if stderr.is_empty() {
            format!("ps exited with status {}", output.status)
        } else {
            stderr
        }));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout
        .lines()
        .filter_map(parse_ps_process_line)
        .take(512)
        .collect())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn parse_ps_process_line(line: &str) -> Option<ActiveVisualProcessInfo> {
    let trimmed = line.trim();
    let (pid, command) = trimmed.split_once(char::is_whitespace)?;
    let pid = pid.trim().parse().ok()?;
    let name = std::path::Path::new(command.trim())
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| command.trim())
        .to_string();
    (!name.is_empty()).then_some(ActiveVisualProcessInfo { pid, name })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visual::VisualProcessSelector;

    #[test]
    fn system_scope_has_no_matched_processes() {
        assert!(matched_processes_for_scope(&VisualScope::System).is_empty());
    }

    #[test]
    fn process_scope_reports_selectors_for_display_fallback() {
        let matched = matched_processes_for_scope(&VisualScope::Processes(vec![
            VisualProcessSelector::Pid(42),
            VisualProcessSelector::NameContains("Chrome".to_string()),
        ]));
        assert_eq!(matched, vec!["pid:42", "name:*Chrome*"]);
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn parses_ps_process_lines() {
        let parsed =
            parse_ps_process_line(" 123 /Applications/Terminal.app/Contents/MacOS/Terminal")
                .expect("valid ps line");
        assert_eq!(parsed.pid, 123);
        assert_eq!(parsed.name, "Terminal");
    }
}

#[cfg(target_os = "macos")]
fn avfoundation_screen_input() -> Option<String> {
    let output = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-f",
            "avfoundation",
            "-list_devices",
            "true",
            "-i",
            "",
        ])
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    stderr.lines().find_map(|line| {
        if !line.contains("Capture screen") {
            return None;
        }
        let (_, rest) = line.rsplit_once('[')?;
        let (index, _) = rest.split_once(']')?;
        Some(format!("{index}:none"))
    })
}

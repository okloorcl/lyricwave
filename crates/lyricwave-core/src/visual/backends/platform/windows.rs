use std::process::Command;

use crate::visual::{
    ActiveVisualProcessInfo, DisplayInfo, VisualCaptureReport, VisualCaptureRequest, VisualError,
};

pub fn capability_note() -> &'static str {
    "Windows system screen capture is available through ffmpeg gdigrab; selected app visual commands fall back to display capture until native Windows Graphics Capture window/app capture is integrated."
}

pub fn list_displays() -> Result<Vec<DisplayInfo>, VisualError> {
    Ok(vec![DisplayInfo {
        id: "windows-main".to_string(),
        name: "Main Display".to_string(),
        is_primary: true,
        width: 1920,
        height: 1080,
    }])
}

pub fn list_active_visual_processes() -> Result<Vec<ActiveVisualProcessInfo>, VisualError> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { \"$($_.Id)`t$($_.ProcessName)\" }",
        ])
        .output()
        .map_err(|err| {
            VisualError::Message(format!("failed to list visual processes with powershell: {err}"))
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(VisualError::Message(if stderr.is_empty() {
            format!("powershell exited with status {}", output.status)
        } else {
            stderr
        }));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.lines().filter_map(parse_process_line).collect())
}

pub fn capture_display(request: &VisualCaptureRequest) -> Result<VisualCaptureReport, VisualError> {
    super::capture_display_with_ffmpeg(
        request,
        super::FfmpegScreenInput::GdiGrab,
        list_displays()?
            .into_iter()
            .next()
            .ok_or_else(|| VisualError::Message("no display found".to_string()))?,
    )
}

fn parse_process_line(line: &str) -> Option<ActiveVisualProcessInfo> {
    let (pid, name) = line.trim().split_once('\t')?;
    let pid = pid.trim().parse().ok()?;
    let name = name.trim();
    (!name.is_empty()).then_some(ActiveVisualProcessInfo {
        pid,
        name: name.to_string(),
    })
}

use crate::visual::{
    ActiveVisualProcessInfo, DisplayInfo, VisualCaptureReport, VisualCaptureRequest, VisualError,
};

pub fn capability_note() -> &'static str {
    "Linux system screen capture is available through ffmpeg x11grab; Wayland/PipeWire and per-app visual capture are still pending native integration."
}

pub fn list_displays() -> Result<Vec<DisplayInfo>, VisualError> {
    Ok(vec![DisplayInfo {
        id: "linux-main".to_string(),
        name: "Main Display".to_string(),
        is_primary: true,
        width: 1920,
        height: 1080,
    }])
}

pub fn list_active_visual_processes() -> Result<Vec<ActiveVisualProcessInfo>, VisualError> {
    Ok(vec![])
}

pub fn capture_display(request: &VisualCaptureRequest) -> Result<VisualCaptureReport, VisualError> {
    super::capture_display_with_ffmpeg(
        request,
        super::FfmpegScreenInput::X11Grab,
        list_displays()?
            .into_iter()
            .next()
            .ok_or_else(|| VisualError::Message("no display found".to_string()))?,
    )
}

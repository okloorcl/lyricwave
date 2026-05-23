use std::path::Path;

use crate::pipeline::AsrFileEngine;

pub struct MockFileAsrProvider;

impl AsrFileEngine for MockFileAsrProvider {
    fn name(&self) -> &'static str {
        "mock-file-asr"
    }

    fn transcribe_file(&self, input_audio: &Path) -> Result<String, String> {
        if input_audio
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
        {
            return std::fs::read_to_string(input_audio)
                .map(|text| text.trim().to_string())
                .map_err(|err| format!("failed to read mock transcript file: {err}"));
        }

        let name = input_audio
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("audio");
        Ok(format!("mock transcript for {name}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_file_name_for_audio_like_input() {
        let text = MockFileAsrProvider
            .transcribe_file(Path::new("/tmp/demo.wav"))
            .unwrap();
        assert_eq!(text, "mock transcript for demo.wav");
    }
}

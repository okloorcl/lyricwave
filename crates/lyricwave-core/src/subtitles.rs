use std::fs;
use std::path::Path;

use crate::pipeline::TranscriptEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleFormat {
    Srt,
    Vtt,
    Lrc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleText {
    Source,
    Translation,
    Both,
}

pub fn write_subtitles(
    path: &Path,
    events: &[TranscriptEvent],
    format: SubtitleFormat,
    text: SubtitleText,
) -> std::io::Result<()> {
    fs::write(path, render_subtitles(events, format, text))
}

pub fn render_subtitles(
    events: &[TranscriptEvent],
    format: SubtitleFormat,
    text: SubtitleText,
) -> String {
    match format {
        SubtitleFormat::Srt => render_srt(events, text),
        SubtitleFormat::Vtt => render_vtt(events, text),
        SubtitleFormat::Lrc => render_lrc(events, text),
    }
}

fn render_srt(events: &[TranscriptEvent], text: SubtitleText) -> String {
    let mut output = String::new();
    for (idx, event) in events.iter().enumerate() {
        let (start_ms, end_ms) = cue_range(event);
        output.push_str(&(idx + 1).to_string());
        output.push('\n');
        output.push_str(&format!(
            "{} --> {}\n",
            format_srt_time(start_ms),
            format_srt_time(end_ms)
        ));
        output.push_str(&cue_text(event, text));
        output.push_str("\n\n");
    }
    output
}

fn render_vtt(events: &[TranscriptEvent], text: SubtitleText) -> String {
    let mut output = String::from("WEBVTT\n\n");
    for event in events {
        let (start_ms, end_ms) = cue_range(event);
        output.push_str(&format!(
            "{} --> {}\n",
            format_vtt_time(start_ms),
            format_vtt_time(end_ms)
        ));
        output.push_str(&cue_text(event, text));
        output.push_str("\n\n");
    }
    output
}

fn render_lrc(events: &[TranscriptEvent], text: SubtitleText) -> String {
    let mut output = String::new();
    for event in events {
        for line in cue_text(event, text).lines() {
            output.push_str(&format!("[{}]{}\n", format_lrc_time(event.start_ms), line));
        }
    }
    output
}

fn cue_text(event: &TranscriptEvent, text: SubtitleText) -> String {
    match text {
        SubtitleText::Source => event.source_text.clone(),
        SubtitleText::Translation => event
            .translated_text
            .clone()
            .unwrap_or_else(|| event.source_text.clone()),
        SubtitleText::Both => match &event.translated_text {
            Some(translated) if !translated.trim().is_empty() => {
                format!("{}\n{}", event.source_text, translated)
            }
            _ => event.source_text.clone(),
        },
    }
}

fn cue_range(event: &TranscriptEvent) -> (u64, u64) {
    let end_ms = if event.end_ms > event.start_ms {
        event.end_ms
    } else {
        event.start_ms + 1
    };
    (event.start_ms, end_ms)
}

fn format_srt_time(ms: u64) -> String {
    let (hours, minutes, seconds, millis) = split_ms(ms);
    format!("{hours:02}:{minutes:02}:{seconds:02},{millis:03}")
}

fn format_vtt_time(ms: u64) -> String {
    let (hours, minutes, seconds, millis) = split_ms(ms);
    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

fn format_lrc_time(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    let centis = (ms % 1000) / 10;
    format!("{minutes:02}:{seconds:02}.{centis:02}")
}

fn split_ms(ms: u64) -> (u64, u64, u64, u64) {
    let hours = ms / 3_600_000;
    let minutes = (ms % 3_600_000) / 60_000;
    let seconds = (ms % 60_000) / 1000;
    let millis = ms % 1000;
    (hours, minutes, seconds, millis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::LanguageTag;

    fn event() -> TranscriptEvent {
        TranscriptEvent {
            source_text: "hello world".to_string(),
            translated_text: Some("你好，世界".to_string()),
            source_language: Some(LanguageTag("en".to_string())),
            target_language: Some(LanguageTag("zh".to_string())),
            start_ms: 1_234,
            end_ms: 65_432,
            is_final: true,
        }
    }

    #[test]
    fn renders_srt_with_bilingual_text() {
        let rendered = render_subtitles(&[event()], SubtitleFormat::Srt, SubtitleText::Both);
        assert_eq!(
            rendered,
            "1\n00:00:01,234 --> 00:01:05,432\nhello world\n你好，世界\n\n"
        );
    }

    #[test]
    fn renders_vtt_with_header() {
        let rendered = render_subtitles(&[event()], SubtitleFormat::Vtt, SubtitleText::Source);
        assert_eq!(
            rendered,
            "WEBVTT\n\n00:00:01.234 --> 00:01:05.432\nhello world\n\n"
        );
    }

    #[test]
    fn renders_lrc_timestamps() {
        let rendered = render_subtitles(&[event()], SubtitleFormat::Lrc, SubtitleText::Translation);
        assert_eq!(rendered, "[00:01.23]你好，世界\n");
    }
}

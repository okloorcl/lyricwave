use std::path::Path;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedLrcLine {
    pub timestamp_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LrcDocument {
    pub metadata: Vec<String>,
    pub lines: Vec<TimedLrcLine>,
}

#[derive(Debug, Error)]
pub enum LrcError {
    #[error("{0}")]
    Message(String),
}

pub fn shift_lrc_file(input: &Path, output: &Path, offset_ms: i64) -> Result<(), LrcError> {
    let content = std::fs::read_to_string(input)
        .map_err(|err| LrcError::Message(format!("failed to read LRC file: {err}")))?;
    let shifted = shift_lrc_text(&content, offset_ms);
    std::fs::write(output, shifted)
        .map_err(|err| LrcError::Message(format!("failed to write LRC file: {err}")))
}

pub fn shift_lrc_text(input: &str, offset_ms: i64) -> String {
    input
        .lines()
        .map(|line| shift_lrc_line(line, offset_ms))
        .collect::<Vec<_>>()
        .join("\n")
        + if input.ends_with('\n') { "\n" } else { "" }
}

pub fn parse_lrc_document(input: &str) -> LrcDocument {
    let mut metadata = Vec::new();
    let mut lines = Vec::new();
    for line in input.lines() {
        let mut rest = line;
        let mut timestamps = Vec::new();
        while let Some((timestamp, tail)) = parse_leading_timestamp(rest) {
            timestamps.push(timestamp);
            rest = tail;
        }
        if timestamps.is_empty() {
            if !line.trim().is_empty() {
                metadata.push(line.to_string());
            }
        } else {
            lines.extend(timestamps.into_iter().map(|timestamp_ms| TimedLrcLine {
                timestamp_ms,
                text: rest.to_string(),
            }));
        }
    }
    lines.sort_by_key(|line| line.timestamp_ms);
    LrcDocument { metadata, lines }
}

pub fn render_lrc_document(document: &LrcDocument) -> String {
    let mut output = String::new();
    for line in &document.metadata {
        output.push_str(line);
        output.push('\n');
    }
    for line in &document.lines {
        output.push('[');
        output.push_str(&format_lrc_time(line.timestamp_ms));
        output.push(']');
        output.push_str(&line.text);
        output.push('\n');
    }
    output
}

pub fn parse_lrc_timestamp(timestamp: &str) -> Result<u64, LrcError> {
    parse_lrc_time(timestamp)
        .ok_or_else(|| LrcError::Message(format!("invalid LRC timestamp: {timestamp}")))
}

fn shift_lrc_line(line: &str, offset_ms: i64) -> String {
    let mut rest = line;
    let mut output = String::new();
    while let Some((timestamp, tail)) = parse_leading_timestamp(rest) {
        output.push('[');
        output.push_str(&format_lrc_time(
            (timestamp as i64 + offset_ms).max(0) as u64
        ));
        output.push(']');
        rest = tail;
    }
    output.push_str(rest);
    output
}

fn parse_leading_timestamp(line: &str) -> Option<(u64, &str)> {
    let after_open = line.strip_prefix('[')?;
    let (timestamp, tail) = after_open.split_once(']')?;
    let ms = parse_lrc_time(timestamp)?;
    Some((ms, tail))
}

fn parse_lrc_time(timestamp: &str) -> Option<u64> {
    let (minutes, rest) = timestamp.split_once(':')?;
    let minutes = minutes.parse::<u64>().ok()?;
    let (seconds, fraction) = rest.split_once('.').unwrap_or((rest, "0"));
    let seconds = seconds.parse::<u64>().ok()?;
    if seconds >= 60 {
        return None;
    }
    let millis = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().ok()? * 100,
        2 => fraction.parse::<u64>().ok()? * 10,
        _ => fraction.get(0..3)?.parse::<u64>().ok()?,
    };
    Some(minutes * 60_000 + seconds * 1000 + millis)
}

fn format_lrc_time(ms: u64) -> String {
    let minutes = ms / 60_000;
    let seconds = (ms % 60_000) / 1000;
    let centis = (ms % 1000) / 10;
    format!("{minutes:02}:{seconds:02}.{centis:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_lrc_timestamps_forward() {
        assert_eq!(
            shift_lrc_text("[00:01.00]hello\n[01:02.34]world", 250),
            "[00:01.25]hello\n[01:02.59]world"
        );
    }

    #[test]
    fn clamps_negative_shift_to_zero() {
        assert_eq!(shift_lrc_text("[00:01.00]hello", -2000), "[00:00.00]hello");
    }

    #[test]
    fn shifts_multiple_timestamps_on_one_line() {
        assert_eq!(
            shift_lrc_text("[00:01.00][00:02.00]hello", 1000),
            "[00:02.00][00:03.00]hello"
        );
    }

    #[test]
    fn parses_and_renders_lrc_document() {
        let doc = parse_lrc_document("[ar:Artist]\n[00:02.00]world\n[00:01.50]hello");
        assert_eq!(doc.metadata, vec!["[ar:Artist]"]);
        assert_eq!(
            doc.lines,
            vec![
                TimedLrcLine {
                    timestamp_ms: 1500,
                    text: "hello".to_string(),
                },
                TimedLrcLine {
                    timestamp_ms: 2000,
                    text: "world".to_string(),
                },
            ]
        );
        assert_eq!(
            render_lrc_document(&doc),
            "[ar:Artist]\n[00:01.50]hello\n[00:02.00]world\n"
        );
    }

    #[test]
    fn parses_lrc_timestamps() {
        assert_eq!(parse_lrc_timestamp("01:02.34").unwrap(), 62_340);
    }
}

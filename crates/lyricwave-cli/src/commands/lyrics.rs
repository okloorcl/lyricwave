use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use lyricwave_core::lrc::{
    LrcDocument, TimedLrcLine, parse_lrc_document, parse_lrc_timestamp, render_lrc_document,
    shift_lrc_file,
};
use lyricwave_core::lyrics::LrcLibClient;
use lyricwave_core::pipeline::TranscriptEvent;
use lyricwave_core::subtitles::{SubtitleFormat, SubtitleText, write_subtitles};

pub fn search(
    query: Option<String>,
    track_name: Option<String>,
    artist_name: Option<String>,
    album_name: Option<String>,
    include_lyrics: bool,
    pretty: bool,
) -> Result<()> {
    let mut records = LrcLibClient::new()
        .search(
            query.as_deref(),
            track_name.as_deref(),
            artist_name.as_deref(),
            album_name.as_deref(),
        )
        .map_err(anyhow::Error::msg)?;
    if !include_lyrics {
        for record in &mut records {
            record.plain_lyrics = None;
            record.synced_lyrics = None;
        }
    }

    print_json(&records, pretty)
}

pub fn get(id: u64, out_lrc: Option<PathBuf>, pretty: bool) -> Result<()> {
    let record = LrcLibClient::new()
        .get_by_id(id)
        .map_err(anyhow::Error::msg)?;

    if let Some(path) = out_lrc {
        LrcLibClient::write_lrc(&record, &path)
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("failed to save LRC to {}", path.display()))?;
    }

    print_json(&record, pretty)
}

pub fn shift(input: PathBuf, out: PathBuf, offset_ms: i64) -> Result<()> {
    shift_lrc_file(&input, &out, offset_ms)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to shift LRC {}", input.display()))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "input_file": input.display().to_string(),
            "output_file": out.display().to_string(),
            "offset_ms": offset_ms
        }))?
    );
    Ok(())
}

pub fn export(
    input: PathBuf,
    out: PathBuf,
    format: SubtitleFormat,
    default_duration_ms: u64,
) -> Result<()> {
    if default_duration_ms == 0 {
        return Err(anyhow::anyhow!(
            "--default-duration-ms must be greater than 0"
        ));
    }
    let text = std::fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", input.display()))?;
    let document = parse_lrc_document(&text);
    if document.lines.is_empty() {
        return Err(anyhow::anyhow!(
            "LRC file has no timestamped lyric lines: {}",
            input.display()
        ));
    }
    let events = lrc_events(&document, default_duration_ms);
    write_subtitles(&out, &events, format, SubtitleText::Source)
        .with_context(|| format!("failed to write {}", out.display()))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "input_file": input.display().to_string(),
            "output_file": out.display().to_string(),
            "lines": events.len(),
            "format": match format {
                SubtitleFormat::Srt => "srt",
                SubtitleFormat::Vtt => "vtt",
                SubtitleFormat::Lrc => "lrc",
            }
        }))?
    );
    Ok(())
}

pub fn cue(
    lyrics_file: PathBuf,
    out: PathBuf,
    audio: Option<PathBuf>,
    player: String,
    interval_ms: Option<u64>,
) -> Result<()> {
    let lines = read_lyric_lines(&lyrics_file)?;
    if lines.is_empty() {
        return Err(anyhow::anyhow!(
            "lyrics file has no non-empty lines: {}",
            lyrics_file.display()
        ));
    }

    let entries = if let Some(interval_ms) = interval_ms {
        lines
            .into_iter()
            .enumerate()
            .map(|(index, line)| (index as u64 * interval_ms, line))
            .collect()
    } else {
        interactive_cue(lines, audio, player)?
    };

    let mut lrc = String::new();
    for (timestamp_ms, line) in entries {
        lrc.push_str(&format!(
            "[{}]{}\n",
            format_lrc_timestamp(timestamp_ms),
            line
        ));
    }
    std::fs::write(&out, lrc).with_context(|| format!("failed to write {}", out.display()))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "lyrics_file": lyrics_file.display().to_string(),
            "output_file": out.display().to_string(),
            "mode": if interval_ms.is_some() { "interval" } else { "interactive" }
        }))?
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn edit(
    input: PathBuf,
    out: PathBuf,
    set_time: Vec<String>,
    shift_line: Vec<String>,
    set_text: Vec<String>,
    delete: Vec<usize>,
    insert: Vec<String>,
) -> Result<()> {
    let text = std::fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", input.display()))?;
    let mut document = parse_lrc_document(&text);
    let scripted = !set_time.is_empty()
        || !shift_line.is_empty()
        || !set_text.is_empty()
        || !delete.is_empty()
        || !insert.is_empty();

    apply_edit_operations(
        &mut document,
        set_time,
        shift_line,
        set_text,
        delete,
        insert,
    )?;

    if !scripted {
        interactive_edit(&mut document)?;
    }

    std::fs::write(&out, render_lrc_document(&document))
        .with_context(|| format!("failed to write {}", out.display()))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "input_file": input.display().to_string(),
            "output_file": out.display().to_string(),
            "lines": document.lines.len(),
            "mode": if scripted { "scripted" } else { "interactive" }
        }))?
    );
    Ok(())
}

pub fn karaoke(
    input: PathBuf,
    audio: Option<PathBuf>,
    player: String,
    offset_ms: i64,
    no_clear: bool,
) -> Result<()> {
    let text = std::fs::read_to_string(&input)
        .with_context(|| format!("failed to read {}", input.display()))?;
    let document = parse_lrc_document(&text);
    if document.lines.is_empty() {
        return Err(anyhow::anyhow!(
            "LRC file has no timestamped lyric lines: {}",
            input.display()
        ));
    }

    let mut child = start_player(audio, player)?;
    let start = Instant::now();
    for (index, line) in document.lines.iter().enumerate() {
        let target_ms = shifted_timestamp_ms(line.timestamp_ms, offset_ms);
        let elapsed_ms = start.elapsed().as_millis() as u64;
        if target_ms > elapsed_ms {
            std::thread::sleep(Duration::from_millis(target_ms - elapsed_ms));
        }
        print_karaoke_line(index + 1, document.lines.len(), line, no_clear)?;
    }

    if let Some(child) = child.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(())
}

fn apply_edit_operations(
    document: &mut LrcDocument,
    set_time: Vec<String>,
    shift_line: Vec<String>,
    set_text: Vec<String>,
    mut delete: Vec<usize>,
    insert: Vec<String>,
) -> Result<()> {
    for item in set_time {
        let (line_index, timestamp) = parse_index_value(&item)?;
        let timestamp_ms = parse_lrc_timestamp(timestamp).map_err(anyhow::Error::msg)?;
        entry_mut(document, line_index)?.timestamp_ms = timestamp_ms;
    }
    for item in shift_line {
        let (line_index, offset) = parse_index_value(&item)?;
        let offset_ms: i64 = offset
            .parse()
            .with_context(|| format!("invalid millisecond offset in {item}"))?;
        let entry = entry_mut(document, line_index)?;
        entry.timestamp_ms = (entry.timestamp_ms as i64 + offset_ms).max(0) as u64;
    }
    for item in set_text {
        let (line_index, text) = parse_index_value(&item)?;
        entry_mut(document, line_index)?.text = text.to_string();
    }
    delete.sort_unstable_by(|a, b| b.cmp(a));
    for line_index in delete {
        if line_index == 0 || line_index > document.lines.len() {
            return Err(anyhow::anyhow!("line index out of range: {line_index}"));
        }
        document.lines.remove(line_index - 1);
    }
    for item in insert {
        let (timestamp, text) = item
            .split_once('=')
            .ok_or_else(|| anyhow::anyhow!("expected TIMESTAMP=TEXT for --insert: {item}"))?;
        document.lines.push(TimedLrcLine {
            timestamp_ms: parse_lrc_timestamp(timestamp).map_err(anyhow::Error::msg)?,
            text: text.to_string(),
        });
    }
    document.lines.sort_by_key(|line| line.timestamp_ms);
    Ok(())
}

fn interactive_edit(document: &mut LrcDocument) -> Result<()> {
    eprintln!(
        "LRC edit commands: list, time N MM:SS.xx, shift N MS, text N VALUE, delete N, insert MM:SS.xx VALUE, write"
    );
    print_document(document);
    let stdin = io::stdin();
    let mut buffer = String::new();
    loop {
        eprint!("lrc-edit> ");
        io::stderr().flush().ok();
        buffer.clear();
        if stdin.read_line(&mut buffer)? == 0 {
            break;
        }
        let command = buffer.trim();
        if command.is_empty() {
            continue;
        }
        if command == "write" || command == "quit" || command == "q" {
            break;
        }
        if command == "list" {
            print_document(document);
            continue;
        }
        apply_interactive_command(document, command)?;
    }
    Ok(())
}

fn apply_interactive_command(document: &mut LrcDocument, command: &str) -> Result<()> {
    if let Some(rest) = command.strip_prefix("time ") {
        let (index, timestamp) = split_index_rest(rest)?;
        entry_mut(document, index)?.timestamp_ms =
            parse_lrc_timestamp(timestamp).map_err(anyhow::Error::msg)?;
    } else if let Some(rest) = command.strip_prefix("shift ") {
        let (index, offset) = split_index_rest(rest)?;
        let offset_ms: i64 = offset.parse().context("invalid shift offset")?;
        let entry = entry_mut(document, index)?;
        entry.timestamp_ms = (entry.timestamp_ms as i64 + offset_ms).max(0) as u64;
    } else if let Some(rest) = command.strip_prefix("text ") {
        let (index, text) = split_index_rest(rest)?;
        entry_mut(document, index)?.text = text.to_string();
    } else if let Some(rest) = command.strip_prefix("delete ") {
        let index: usize = rest.trim().parse().context("invalid delete index")?;
        if index == 0 || index > document.lines.len() {
            return Err(anyhow::anyhow!("line index out of range: {index}"));
        }
        document.lines.remove(index - 1);
    } else if let Some(rest) = command.strip_prefix("insert ") {
        let (timestamp, text) = rest
            .split_once(char::is_whitespace)
            .ok_or_else(|| anyhow::anyhow!("usage: insert MM:SS.xx text"))?;
        document.lines.push(TimedLrcLine {
            timestamp_ms: parse_lrc_timestamp(timestamp).map_err(anyhow::Error::msg)?,
            text: text.trim_start().to_string(),
        });
    } else {
        return Err(anyhow::anyhow!("unknown edit command: {command}"));
    }
    document.lines.sort_by_key(|line| line.timestamp_ms);
    print_document(document);
    Ok(())
}

fn print_document(document: &LrcDocument) {
    for (index, line) in document.lines.iter().enumerate() {
        eprintln!(
            "{:>3}. [{}]{}",
            index + 1,
            format_lrc_timestamp(line.timestamp_ms),
            line.text
        );
    }
}

fn entry_mut(document: &mut LrcDocument, line_index: usize) -> Result<&mut TimedLrcLine> {
    if line_index == 0 {
        return Err(anyhow::anyhow!("line index is 1-based"));
    }
    document
        .lines
        .get_mut(line_index - 1)
        .ok_or_else(|| anyhow::anyhow!("line index out of range: {line_index}"))
}

fn parse_index_value(input: &str) -> Result<(usize, &str)> {
    let (index, value) = input
        .split_once('=')
        .ok_or_else(|| anyhow::anyhow!("expected INDEX=VALUE: {input}"))?;
    let index = index
        .trim()
        .parse()
        .with_context(|| format!("invalid line index in {input}"))?;
    Ok((index, value))
}

fn split_index_rest(input: &str) -> Result<(usize, &str)> {
    let trimmed = input.trim();
    let (index, rest) = trimmed
        .split_once(char::is_whitespace)
        .ok_or_else(|| anyhow::anyhow!("expected line index and value"))?;
    let index = index.parse().context("invalid line index")?;
    Ok((index, rest.trim_start()))
}

fn read_lyric_lines(path: &PathBuf) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

fn lrc_events(document: &LrcDocument, default_duration_ms: u64) -> Vec<TranscriptEvent> {
    document
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let next_start = document
                .lines
                .get(index + 1)
                .map(|next| next.timestamp_ms)
                .unwrap_or(line.timestamp_ms + default_duration_ms);
            TranscriptEvent {
                source_text: line.text.clone(),
                translated_text: None,
                source_language: None,
                target_language: None,
                start_ms: line.timestamp_ms,
                end_ms: next_start.max(line.timestamp_ms + 1),
                is_final: true,
            }
        })
        .collect()
}

fn print_karaoke_line(
    index: usize,
    total: usize,
    line: &TimedLrcLine,
    no_clear: bool,
) -> Result<()> {
    let mut stdout = io::stdout();
    if !no_clear {
        write!(stdout, "\x1b[2J\x1b[H")?;
    }
    writeln!(
        stdout,
        "[{index}/{total}] {}",
        format_lrc_timestamp(line.timestamp_ms)
    )?;
    writeln!(stdout, "{}", line.text)?;
    stdout.flush()?;
    Ok(())
}

fn shifted_timestamp_ms(timestamp_ms: u64, offset_ms: i64) -> u64 {
    (timestamp_ms as i64 + offset_ms).max(0) as u64
}

fn interactive_cue(
    lines: Vec<String>,
    audio: Option<PathBuf>,
    player: String,
) -> Result<Vec<(u64, String)>> {
    let mut child = start_player(audio, player)?;
    eprintln!("Press Enter once for each lyric line. Ctrl+C exits without saving.");
    let start = Instant::now();
    let mut entries = Vec::with_capacity(lines.len());
    let stdin = io::stdin();
    let mut buffer = String::new();
    for line in lines {
        eprint!("cue: {line}");
        io::stderr().flush().ok();
        buffer.clear();
        stdin
            .read_line(&mut buffer)
            .context("failed to read cue input")?;
        entries.push((start.elapsed().as_millis() as u64, line));
    }

    if let Some(child) = child.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(entries)
}

fn start_player(audio: Option<PathBuf>, player: String) -> Result<Option<Child>> {
    let Some(audio) = audio else {
        return Ok(None);
    };
    let child = Command::new(&player)
        .arg("-nodisp")
        .arg("-autoexit")
        .arg(&audio)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("failed to start player {player} for {}", audio.display()))?;
    Ok(Some(child))
}

fn format_lrc_timestamp(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    let centiseconds = (ms % 1000) / 10;
    format!("{minutes:02}:{seconds:02}.{centiseconds:02}")
}

fn print_json<T>(value: &T, pretty: bool) -> Result<()>
where
    T: serde::Serialize,
{
    if pretty {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        println!("{}", serde_json::to_string(value)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_timestamp_clamps_to_zero() {
        assert_eq!(shifted_timestamp_ms(250, -500), 0);
        assert_eq!(shifted_timestamp_ms(250, 500), 750);
    }

    #[test]
    fn lrc_events_use_next_timestamp_as_end() {
        let document = parse_lrc_document("[00:01.00]first\n[00:03.00]second\n");
        let events = lrc_events(&document, 2_500);
        assert_eq!(events[0].start_ms, 1_000);
        assert_eq!(events[0].end_ms, 3_000);
        assert_eq!(events[1].start_ms, 3_000);
        assert_eq!(events[1].end_ms, 5_500);
    }
}

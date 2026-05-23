use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

use anyhow::{Context, Result};
use lyricwave_core::lrc::shift_lrc_file;
use lyricwave_core::lyrics::LrcLibClient;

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

use std::path::PathBuf;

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

use std::path::PathBuf;

use anyhow::{Context, Result};
use lyricwave_core::lyrics::LrcLibClient;
use lyricwave_core::music::{MusicIdentifyRequest, identify_music};
use serde_json::json;

pub fn identify(
    audio: PathBuf,
    api_key: Option<String>,
    fpcalc_bin: String,
    pretty: bool,
) -> Result<()> {
    let api_key = api_key
        .or_else(|| std::env::var("ACOUSTID_API_KEY").ok())
        .context("missing AcoustID API key; pass --api-key or set ACOUSTID_API_KEY")?;
    let report = identify_music(&MusicIdentifyRequest {
        audio_path: audio,
        api_key,
        fpcalc_bin,
    })
    .map_err(anyhow::Error::msg)?;

    if pretty {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("{}", serde_json::to_string(&report)?);
    }
    Ok(())
}

pub fn lyrics(
    audio: PathBuf,
    api_key: Option<String>,
    fpcalc_bin: String,
    out_lrc: Option<PathBuf>,
    pretty: bool,
) -> Result<()> {
    let api_key = api_key
        .or_else(|| std::env::var("ACOUSTID_API_KEY").ok())
        .context("missing AcoustID API key; pass --api-key or set ACOUSTID_API_KEY")?;
    let report = identify_music(&MusicIdentifyRequest {
        audio_path: audio,
        api_key,
        fpcalc_bin,
    })
    .map_err(anyhow::Error::msg)?;
    let recording = report
        .results
        .iter()
        .flat_map(|result| result.recordings.iter())
        .find(|recording| recording.title.is_some())
        .context("music identification returned no MusicBrainz recording title")?;
    let title = recording.title.as_deref().unwrap_or_default();
    let artist = recording
        .artists
        .first()
        .and_then(|artist| artist.name.as_deref());
    let lyrics_record = LrcLibClient::new()
        .search(None, Some(title), artist, None)
        .map_err(anyhow::Error::msg)?
        .into_iter()
        .find(|record| record.synced_lyrics.is_some())
        .context("LRCLIB returned no synced lyrics for recognized recording")?;

    if let Some(path) = out_lrc {
        LrcLibClient::write_lrc(&lyrics_record, &path)
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("failed to save LRC to {}", path.display()))?;
    }

    let output = json!({
        "recognized_title": title,
        "recognized_artist": artist,
        "music": report,
        "lyrics": lyrics_record,
    });
    if pretty {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("{}", serde_json::to_string(&output)?);
    }
    Ok(())
}

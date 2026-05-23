use std::path::PathBuf;

use anyhow::{Context, Result};
use lyricwave_core::music::{MusicIdentifyRequest, identify_music};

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

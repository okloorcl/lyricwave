use std::path::Path;

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct LrcLibClient {
    base_url: String,
    user_agent: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsRecord {
    pub id: u64,
    pub track_name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration: Option<f64>,
    pub instrumental: bool,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
}

#[derive(Debug, Error)]
pub enum LyricsError {
    #[error("{0}")]
    Message(String),
}

impl LrcLibClient {
    pub fn new() -> Self {
        Self {
            base_url: "https://lrclib.net".to_string(),
            user_agent: "lyricwave/0.1.0 (https://github.com/tianrking/lyricwave)".to_string(),
        }
    }

    pub fn search(
        &self,
        query: Option<&str>,
        track_name: Option<&str>,
        artist_name: Option<&str>,
        album_name: Option<&str>,
    ) -> Result<Vec<LyricsRecord>, LyricsError> {
        if query.is_none() && track_name.is_none() {
            return Err(LyricsError::Message(
                "lyrics search requires --query or --track-name".to_string(),
            ));
        }

        let mut params = Vec::new();
        push_param(&mut params, "q", query);
        push_param(&mut params, "track_name", track_name);
        push_param(&mut params, "artist_name", artist_name);
        push_param(&mut params, "album_name", album_name);

        let response = self
            .client()
            .get(format!("{}/api/search", self.base_url))
            .query(&params)
            .send()
            .map_err(|err| LyricsError::Message(format!("LRCLIB search request failed: {err}")))?;
        parse_response(response, "LRCLIB search")
    }

    pub fn get_by_id(&self, id: u64) -> Result<LyricsRecord, LyricsError> {
        let response = self
            .client()
            .get(format!("{}/api/get/{id}", self.base_url))
            .send()
            .map_err(|err| LyricsError::Message(format!("LRCLIB get request failed: {err}")))?;
        parse_response(response, "LRCLIB get")
    }

    pub fn write_lrc(record: &LyricsRecord, path: &Path) -> Result<(), LyricsError> {
        let synced = record.synced_lyrics.as_ref().ok_or_else(|| {
            LyricsError::Message(format!(
                "lyrics record {} does not contain synced lyrics",
                record.id
            ))
        })?;
        std::fs::write(path, synced)
            .map_err(|err| LyricsError::Message(format!("failed to write lrc file: {err}")))
    }

    fn client(&self) -> Client {
        Client::builder()
            .user_agent(self.user_agent.clone())
            .build()
            .unwrap_or_else(|_| Client::new())
    }
}

impl Default for LrcLibClient {
    fn default() -> Self {
        Self::new()
    }
}

fn push_param<'a>(params: &mut Vec<(&'a str, &'a str)>, key: &'a str, value: Option<&'a str>) {
    if let Some(value) = value {
        if !value.trim().is_empty() {
            params.push((key, value));
        }
    }
}

fn parse_response<T>(response: reqwest::blocking::Response, label: &str) -> Result<T, LyricsError>
where
    T: serde::de::DeserializeOwned,
{
    let status = response.status();
    let body = response
        .text()
        .map_err(|err| LyricsError::Message(format!("failed to read {label} response: {err}")))?;

    if !status.is_success() {
        return Err(LyricsError::Message(format!(
            "{label} failed with {status}: {body}"
        )));
    }

    serde_json::from_str(&body)
        .map_err(|err| LyricsError::Message(format!("failed to parse {label} response: {err}")))
}

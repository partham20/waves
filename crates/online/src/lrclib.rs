//! Lyrics from LRCLIB (lrclib.net), a free, open database of synced lyrics.
//! Only the song's title, artist, album and length are sent.

use std::time::Duration;

use serde::Deserialize;

use crate::OnlineError;

const API: &str = "https://lrclib.net/api";

/// WAVES_LRCLIB_URL points Waves at another server, for testing.
fn api() -> String {
    std::env::var("WAVES_LRCLIB_URL").unwrap_or_else(|_| API.to_string())
}

/// What LRCLIB has for a song: synced LRC text, plain text, or both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineLyrics {
    #[serde(default)]
    pub track_name: String,
    #[serde(default)]
    pub artist_name: String,
    #[serde(default)]
    pub duration: Seconds,
    #[serde(default)]
    pub instrumental: bool,
    pub synced_lyrics: Option<String>,
    pub plain_lyrics: Option<String>,
}

/// LRCLIB sends the length in seconds, sometimes with decimals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Seconds(pub f64);

impl Eq for Seconds {}

impl OnlineLyrics {
    /// The best text to show: synced if there is any.
    pub fn text(&self) -> Option<&str> {
        self.synced_lyrics
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(self
                .plain_lyrics
                .as_deref()
                .filter(|s| !s.trim().is_empty()))
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .user_agent(concat!(
            "Waves/",
            env!("CARGO_PKG_VERSION"),
            " (https://github.com/partham20/waves)"
        ))
        .build()
        .into()
}

/// Finds lyrics for a song. Ok(None) means LRCLIB has none.
pub fn find(
    artist: &str,
    title: &str,
    album: &str,
    duration_ms: u64,
) -> Result<Option<OnlineLyrics>, OnlineError> {
    let agent = agent();
    let secs = (duration_ms as f64 / 1000.0).round() as u64;

    // An exact match first: same title, artist and length.
    let mut req = agent
        .get(format!("{}/get", api()))
        .query("track_name", title)
        .query("artist_name", artist);
    if !album.is_empty() {
        req = req.query("album_name", album);
    }
    if secs > 0 {
        req = req.query("duration", secs.to_string());
    }
    match req.call() {
        Ok(mut resp) => {
            let found: OnlineLyrics =
                serde_json::from_str(&resp.body_mut().read_to_string().map_err(http)?)
                    .map_err(|e| OnlineError::Failed(e.to_string()))?;
            if found.text().is_some() {
                return Ok(Some(found));
            }
        }
        Err(ureq::Error::StatusCode(404)) => {}
        Err(e) => return Err(http(e)),
    }

    // Then a search, keeping the closest length.
    let mut resp = agent
        .get(format!("{}/search", api()))
        .query("track_name", title)
        .query("artist_name", artist)
        .call()
        .map_err(http)?;
    let list: Vec<OnlineLyrics> =
        serde_json::from_str(&resp.body_mut().read_to_string().map_err(http)?)
            .map_err(|e| OnlineError::Failed(e.to_string()))?;
    Ok(best_match(list, secs))
}

/// The result with lyrics whose length is closest to the song's (within
/// 5 seconds when the length is known); synced lyrics win a tie.
pub fn best_match(list: Vec<OnlineLyrics>, secs: u64) -> Option<OnlineLyrics> {
    list.into_iter()
        .filter(|l| l.text().is_some())
        .filter(|l| secs == 0 || (l.duration.0 - secs as f64).abs() <= 5.0)
        .min_by(|a, b| {
            let da = (a.duration.0 - secs as f64).abs()
                + if a.synced_lyrics.is_some() { 0.0 } else { 1.0 };
            let db = (b.duration.0 - secs as f64).abs()
                + if b.synced_lyrics.is_some() { 0.0 } else { 1.0 };
            da.total_cmp(&db)
        })
}

fn http(e: impl std::fmt::Display) -> OnlineError {
    OnlineError::Failed(format!("couldn't reach LRCLIB: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_picks_closest() {
        let json = r#"[
            {"trackName":"Yellow","artistName":"Coldplay","duration":269.0,"instrumental":false,"syncedLyrics":null,"plainLyrics":"Look at the stars"},
            {"trackName":"Yellow","artistName":"Coldplay","duration":267.0,"instrumental":false,"syncedLyrics":"[00:33.68] Look at the stars","plainLyrics":"Look at the stars"},
            {"trackName":"Yellow (Live)","artistName":"Coldplay","duration":320.0,"instrumental":false,"syncedLyrics":"[00:01.00] x","plainLyrics":null}
        ]"#;
        let list: Vec<OnlineLyrics> = serde_json::from_str(json).unwrap();
        let best = best_match(list.clone(), 268).unwrap();
        assert!(best.text().unwrap().starts_with("[00:33.68]"));
        assert!(best_match(list, 400).is_none());
    }
}

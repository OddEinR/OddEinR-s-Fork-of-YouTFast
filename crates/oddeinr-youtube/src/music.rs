//! Anonymous YouTube Music song search, kept apart from the YouTube search.
//! The request and row layout follow Aeri (grapedjuice, GPL-3.0-only).

use std::sync::mpsc;
use std::time::Duration;

use reqwest::redirect::Policy;
use serde_json::{Value, json};

const ENDPOINT: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
const ORIGIN: &str = "https://music.youtube.com";
/// The "Songs" filter.
const SONGS: &str = "EgWKAQIIAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D";
const LIMIT: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub video_id: String,
    pub title: String,
    /// Artist, album and duration, as YouTube Music words them.
    pub detail: String,
    pub thumbnail: Option<String>,
}

pub type Answer = Result<Vec<Song>, ()>;

/// Searches on a worker thread; `wake` runs once the answer is ready.
pub fn spawn_search(query: String, wake: impl FnOnce() + Send + 'static) -> mpsc::Receiver<Answer> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        // The receiver is gone when a newer search has replaced this one.
        let _ = sender.send(search(&query));
        wake();
    });
    receiver
}

fn search(query: &str) -> Answer {
    let timeout = Duration::from_secs(20);
    let client = oddeinr_http::client(timeout, timeout, Policy::none()).ok_or(())?;
    let body = json!({
        "context": { "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20261216.01.00",
            "hl": "en",
        }},
        "query": query,
        "params": SONGS,
    });
    let request = client
        .post(ENDPOINT)
        .header("Content-Type", "application/json")
        .header("Origin", ORIGIN)
        .body(body.to_string());
    let response = oddeinr_http::send(request).map_err(|_| ())?;
    if !response.status().is_success() {
        return Err(());
    }
    let bytes = oddeinr_http::bounded(response, LIMIT).map_err(|_| ())?;
    let answer: Value = serde_json::from_slice(&bytes).map_err(|_| ())?;
    Ok(parse(&answer))
}

fn parse(answer: &Value) -> Vec<Song> {
    let mut songs = Vec::new();
    collect(answer, &mut songs);
    songs
}

fn collect(value: &Value, songs: &mut Vec<Song>) {
    match value {
        Value::Object(map) => {
            if let Some(row) = map.get("musicResponsiveListItemRenderer") {
                songs.extend(song(row));
            } else {
                map.values().for_each(|child| collect(child, songs));
            }
        }
        Value::Array(list) => list.iter().for_each(|child| collect(child, songs)),
        _ => {}
    }
}

fn column(row: &Value, index: usize) -> &Value {
    &row["flexColumns"][index]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
}

fn joined(runs: &Value) -> String {
    runs.as_array()
        .into_iter()
        .flatten()
        .filter_map(|run| run["text"].as_str())
        .collect()
}

fn song(row: &Value) -> Option<Song> {
    let video_id = row["playlistItemData"]["videoId"]
        .as_str()
        .or_else(|| column(row, 0)[0]["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str())?;
    let title = joined(column(row, 0));
    if title.is_empty() {
        return None;
    }
    let thumbnail = row["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"]
        .as_array()
        .and_then(|list| list.last())
        .and_then(|item| item["url"].as_str())
        .filter(|url| url.starts_with("https://"))
        .map(str::to_owned);
    Some(Song {
        video_id: video_id.to_owned(),
        title,
        detail: joined(column(row, 1)),
        thumbnail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_song_rows_and_skips_rows_without_a_video() {
        let text = |t: &str| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": t }] } } });
        let answer = json!({ "contents": [
            { "musicResponsiveListItemRenderer": {
                "playlistItemData": { "videoId": "abc" },
                "flexColumns": [text("Title"), text("Artist • 3:22")],
            }},
            { "musicResponsiveListItemRenderer": { "flexColumns": [text("An artist")] } },
        ]});
        let songs = parse(&answer);
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].video_id, "abc");
        assert_eq!(songs[0].detail, "Artist • 3:22");
    }
}

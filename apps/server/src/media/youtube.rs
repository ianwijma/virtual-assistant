//! A client for YouTube's official search API (Data API v3), with the install
//! owner's own key. A device plays a video in YouTube's own player, so only the
//! video id goes to it.

use heem_core::ports::PortError;
use heem_protocol::media::{MediaItem, MediaSourceKind};
use reqwest::Url;
use serde_json::Value;

use super::remote::{API_TIMEOUT, bad_address, list, status_error, text, unreachable};

/// The address of the API.
pub const API_BASE_URL: &str = "https://www.googleapis.com/youtube/v3";

/// The fixed host of the thumbnails.
const THUMBNAIL_BASE_URL: &str = "https://i.ytimg.com";

/// Whether `id` is shaped like a YouTube video id: 11 letters, digits, `-` or `_`.
pub fn valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// A video that exists, to test a key with. A `videos.list` call costs 1 unit of
/// quota; a search costs 100.
const KNOWN_VIDEO_ID: &str = "dQw4w9WgXcQ";

/// The install's YouTube key.
#[derive(Clone)]
pub struct YouTubeClient {
    http: reqwest::Client,
    base_url: String,
    api_key: String,
}

impl YouTubeClient {
    /// A client for the API at `base_url`.
    pub fn new(http: reqwest::Client, base_url: &str, api_key: impl Into<String>) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            api_key: api_key.into(),
        }
    }

    async fn call(&self, path: &str, params: &[(&str, &str)]) -> Result<Value, PortError> {
        let mut url = Url::parse(&format!("{}{path}", self.base_url)).map_err(bad_address)?;
        url.query_pairs_mut()
            .extend_pairs(params)
            .append_pair("key", &self.api_key);
        let response = self
            .http
            .get(url)
            .timeout(API_TIMEOUT)
            .send()
            .await
            .map_err(unreachable)?;
        let status = response.status();
        if status.is_success() {
            return response.json().await.map_err(unreachable);
        }
        // YouTube's own text can echo the key: only the status counts.
        Err(match status.as_u16() {
            400 | 401 | 403 => {
                PortError::refused("YouTube did not accept the key, or its quota is used up")
            }
            _ => status_error(status),
        })
    }

    /// The request for a video's thumbnail. It goes to YouTube's image host, by
    /// the video id, with no key.
    pub fn cover_request(&self, video_id: &str) -> Result<reqwest::Request, PortError> {
        if !valid_video_id(video_id) {
            return Err(PortError::refused("not a valid YouTube video id"));
        }
        let mut url = Url::parse(THUMBNAIL_BASE_URL).map_err(bad_address)?;
        url.path_segments_mut()
            .map_err(|()| bad_address("no path"))?
            .extend(["vi", video_id, "mqdefault.jpg"]);
        self.http.get(url).build().map_err(unreachable)
    }

    /// Whether the key is accepted.
    pub async fn ping(&self) -> Result<(), PortError> {
        self.call("/videos", &[("part", "id"), ("id", KNOWN_VIDEO_ID)])
            .await
            .map(|_| ())
    }

    /// Videos that match a search, as items of the source `source_id`.
    pub async fn search(&self, source_id: &str, query: &str) -> Result<Vec<MediaItem>, PortError> {
        let answer = self
            .call(
                "/search",
                &[
                    ("part", "snippet"),
                    ("type", "video"),
                    ("videoEmbeddable", "true"),
                    ("maxResults", "10"),
                    ("q", query),
                ],
            )
            .await?;
        Ok(list(&answer, "items")
            .iter()
            .filter_map(|found| {
                let video_id = text(&found["id"], "videoId")?;
                let snippet = &found["snippet"];
                Some(MediaItem {
                    source_id: source_id.to_owned(),
                    source_kind: MediaSourceKind::YouTube,
                    item_id: video_id,
                    title: text(snippet, "title")?,
                    artist_name: text(snippet, "channelTitle"),
                    album_name: None,
                    duration_seconds: None,
                    // The thumbnail goes through this server's cover route, which
                    // the service sets up.
                    cover_url: None,
                })
            })
            .collect())
    }
}

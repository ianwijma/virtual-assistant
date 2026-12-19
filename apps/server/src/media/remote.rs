//! What the source clients return, before the service turns it into protocol
//! messages, and the small helpers the clients share.

use std::time::Duration;

use heem_core::ports::PortError;
use serde_json::Value;

/// How long a call to a source's API may take. A stream has no such limit.
pub const API_TIMEOUT: Duration = Duration::from_secs(15);

/// A track as a music server describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteTrack {
    pub track_id: String,
    pub title: String,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    pub duration_seconds: Option<u32>,
    /// The id to ask the server's cover call for.
    pub cover_id: Option<String>,
}

/// An album as a music server describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteAlbum {
    pub album_id: String,
    pub album_name: String,
    pub artist_name: Option<String>,
    pub release_year: Option<u16>,
    pub track_count: Option<u32>,
    pub cover_id: Option<String>,
}

/// An artist as a music server describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteArtist {
    pub artist_id: String,
    pub artist_name: String,
    pub album_count: Option<u32>,
    pub cover_id: Option<String>,
}

/// A failed call, without the address: it can hold a login or a key.
pub fn unreachable(error: reqwest::Error) -> PortError {
    PortError::unavailable(error.without_url().to_string())
}

/// A server address that does not parse.
pub fn bad_address(error: impl std::fmt::Display) -> PortError {
    PortError::other(format!("the server address is not valid: {error}"))
}

/// A text field of a JSON object.
pub fn text(object: &Value, key: &str) -> Option<String> {
    object.get(key)?.as_str().map(str::to_owned)
}

/// A whole number field of a JSON object.
pub fn number(object: &Value, key: &str) -> Option<u64> {
    object.get(key)?.as_u64()
}

/// A number field that fits in a `u32`.
pub fn small_number(object: &Value, key: &str) -> Option<u32> {
    number(object, key).and_then(|n| u32::try_from(n).ok())
}

/// The array field of a JSON object. A missing field is an empty array.
pub fn list<'a>(object: &'a Value, key: &str) -> &'a [Value] {
    object
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
}

/// The part of `all` that starts at `offset` and holds at most `limit`.
pub fn page<T>(all: Vec<T>, offset: u32, limit: u32) -> Vec<T> {
    all.into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .collect()
}

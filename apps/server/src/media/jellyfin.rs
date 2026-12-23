//! A client for a Jellyfin server. The password is used once, to get an access
//! token. Only the token is kept.

use heem_core::ports::PortError;
use reqwest::Url;
use serde_json::{Value, json};

use super::remote::{
    API_TIMEOUT, RemoteAlbum, RemoteArtist, RemoteTrack, bad_address, list, small_number,
    status_error, text, unreachable,
};

/// How many tracks a search returns.
const TRACK_COUNT: &str = "10";

/// How many albums an album search returns.
const ALBUM_COUNT: &str = "5";

/// Jellyfin counts time in ticks of 100 nanoseconds.
const TICKS_PER_SECOND: u64 = 10_000_000;

/// One Jellyfin server and the signed-in user on it.
#[derive(Clone)]
pub struct JellyfinClient {
    http: reqwest::Client,
    base_url: String,
    access_token: String,
    user_id: String,
}

/// The `Authorization` header of a call, with the access token once there is one.
fn authorization(access_token: Option<&str>) -> String {
    let mut header = format!(
        "MediaBrowser Client=\"Heem\", Device=\"Heem server\", DeviceId=\"heem-server\", Version=\"{}\"",
        env!("CARGO_PKG_VERSION")
    );
    if let Some(access_token) = access_token {
        header.push_str(&format!(", Token=\"{access_token}\""));
    }
    header
}

/// Whether `id` has the form of a Jellyfin id: a GUID, with or without dashes.
pub fn valid_id(id: &str) -> bool {
    let hex = |part: &str| part.bytes().all(|byte| byte.is_ascii_hexdigit());
    match id.len() {
        32 => hex(id),
        36 => {
            let parts: Vec<&str> = id.split('-').collect();
            parts.len() == 5
                && parts
                    .iter()
                    .zip([8, 4, 4, 4, 12])
                    .all(|(part, length)| part.len() == length && hex(part))
        }
        _ => false,
    }
}

/// An id that is safe to put in the address of a call.
fn checked(id: &str) -> Result<&str, PortError> {
    if valid_id(id) {
        Ok(id)
    } else {
        Err(PortError::refused("not a valid Jellyfin id"))
    }
}

/// The address of a call: the server's address with `segments` added to its
/// path, one by one, so that no id can reach another path. The server may sit
/// under a path of its own, such as `/jellyfin`.
fn endpoint(base_url: &str, segments: &[&str], params: &[(&str, &str)]) -> Result<Url, PortError> {
    let mut url = Url::parse(base_url).map_err(bad_address)?;
    url.path_segments_mut()
        .map_err(|()| bad_address("it cannot have a path"))?
        .pop_if_empty()
        .extend(segments);
    if !params.is_empty() {
        url.query_pairs_mut().extend_pairs(params);
    }
    Ok(url)
}

impl JellyfinClient {
    /// A client for the server at `base_url`, for a user that is signed in.
    pub fn new(
        http: reqwest::Client,
        base_url: &str,
        access_token: impl Into<String>,
        user_id: impl Into<String>,
    ) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            access_token: access_token.into(),
            user_id: user_id.into(),
        }
    }

    /// Sign in with a password. Gives the access token and the user's id.
    pub async fn authenticate(
        http: &reqwest::Client,
        base_url: &str,
        user: &str,
        password: &str,
    ) -> Result<(String, String), PortError> {
        let url = endpoint(base_url, &["Users", "AuthenticateByName"], &[])?;
        let response = http
            .post(url)
            .header("Authorization", authorization(None))
            .json(&json!({ "Username": user, "Pw": password }))
            .timeout(API_TIMEOUT)
            .send()
            .await
            .map_err(unreachable)?;
        if !response.status().is_success() {
            return Err(status_error(response.status()));
        }
        let body: Value = response.json().await.map_err(unreachable)?;
        let access_token = text(&body, "AccessToken");
        let user_id = text(&body["User"], "Id");
        let (access_token, user_id) = access_token
            .zip(user_id)
            .ok_or_else(|| PortError::other("the server's login answer has no access token"))?;
        // The user's id goes into later calls: it must be an id.
        checked(&user_id)?;
        Ok((access_token, user_id))
    }

    fn url(&self, segments: &[&str], params: &[(&str, &str)]) -> Result<Url, PortError> {
        endpoint(&self.base_url, segments, params)
    }

    fn get(&self, url: Url) -> reqwest::RequestBuilder {
        self.http
            .get(url)
            .header("Authorization", authorization(Some(&self.access_token)))
    }

    /// Make a call and give its JSON answer.
    async fn call(&self, segments: &[&str], params: &[(&str, &str)]) -> Result<Value, PortError> {
        let response = self
            .get(self.url(segments, params)?)
            .timeout(API_TIMEOUT)
            .send()
            .await
            .map_err(unreachable)?;
        if !response.status().is_success() {
            return Err(status_error(response.status()));
        }
        response.json().await.map_err(unreachable)
    }

    /// Whether the server answers and accepts the token.
    pub async fn ping(&self) -> Result<(), PortError> {
        self.call(&["Users", "Me"], &[]).await.map(|_| ())
    }

    /// Tracks that match a search.
    pub async fn search(&self, query: &str) -> Result<Vec<RemoteTrack>, PortError> {
        let answer = self
            .call(
                &["Items"],
                &[
                    ("searchTerm", query),
                    ("includeItemTypes", "Audio"),
                    ("recursive", "true"),
                    ("limit", TRACK_COUNT),
                    ("userId", &self.user_id),
                ],
            )
            .await?;
        Ok(list(&answer, "Items").iter().filter_map(track).collect())
    }

    /// Albums that match a search.
    pub async fn search_albums(&self, query: &str) -> Result<Vec<RemoteAlbum>, PortError> {
        let answer = self
            .call(
                &["Items"],
                &[
                    ("searchTerm", query),
                    ("includeItemTypes", "MusicAlbum"),
                    ("recursive", "true"),
                    ("limit", ALBUM_COUNT),
                    ("userId", &self.user_id),
                    ("fields", "ChildCount"),
                ],
            )
            .await?;
        Ok(list(&answer, "Items").iter().filter_map(album).collect())
    }

    /// An album and its tracks.
    pub async fn album_tracks(
        &self,
        album_id: &str,
    ) -> Result<(RemoteAlbum, Vec<RemoteTrack>), PortError> {
        let album_id = checked(album_id)?;
        let found = self
            .call(
                &["Items"],
                &[
                    ("ids", album_id),
                    ("userId", &self.user_id),
                    ("fields", "ChildCount"),
                ],
            )
            .await?;
        let album = list(&found, "Items")
            .iter()
            .find_map(album)
            .ok_or_else(|| PortError::not_found("no such album"))?;
        let tracks = self
            .call(
                &["Items"],
                &[
                    ("parentId", album_id),
                    ("includeItemTypes", "Audio"),
                    ("sortBy", "ParentIndexNumber,IndexNumber"),
                    ("userId", &self.user_id),
                ],
            )
            .await?;
        Ok((
            album,
            list(&tracks, "Items").iter().filter_map(track).collect(),
        ))
    }

    /// A page of the album artists.
    pub async fn artists(&self, offset: u32, limit: u32) -> Result<Vec<RemoteArtist>, PortError> {
        let answer = self
            .call(
                &["Artists", "AlbumArtists"],
                &[
                    ("userId", &self.user_id),
                    ("startIndex", &offset.to_string()),
                    ("limit", &limit.to_string()),
                ],
            )
            .await?;
        Ok(list(&answer, "Items")
            .iter()
            .filter_map(|found| {
                Some(RemoteArtist {
                    artist_id: text(found, "Id")?,
                    artist_name: text(found, "Name")?,
                    album_count: None,
                    cover_id: has_picture(found).then(|| text(found, "Id")).flatten(),
                })
            })
            .collect())
    }

    /// A page of albums: all by name, or the albums of one artist.
    pub async fn albums(
        &self,
        artist_id: Option<&str>,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<RemoteAlbum>, PortError> {
        let start = offset.to_string();
        let size = limit.to_string();
        let mut params = vec![
            ("includeItemTypes", "MusicAlbum"),
            ("recursive", "true"),
            ("sortBy", "SortName"),
            ("startIndex", start.as_str()),
            ("limit", size.as_str()),
            ("userId", self.user_id.as_str()),
            ("fields", "ChildCount"),
        ];
        if let Some(artist_id) = artist_id {
            params.push(("albumArtistIds", checked(artist_id)?));
        }
        let answer = self.call(&["Items"], &params).await?;
        Ok(list(&answer, "Items").iter().filter_map(album).collect())
    }

    /// The request for the bytes of a track, as they are stored.
    pub fn stream_request(&self, track_id: &str) -> Result<reqwest::Request, PortError> {
        let url = self.url(
            &["Audio", checked(track_id)?, "stream"],
            &[("static", "true")],
        )?;
        self.get(url).build().map_err(unreachable)
    }

    /// The request for a cover picture.
    pub fn cover_request(&self, cover_id: &str) -> Result<reqwest::Request, PortError> {
        let url = self.url(
            &["Items", checked(cover_id)?, "Images", "Primary"],
            &[("maxHeight", "300")],
        )?;
        self.get(url).build().map_err(unreachable)
    }
}

/// Whether an item has a picture of its own.
fn has_picture(found: &Value) -> bool {
    found["ImageTags"].get("Primary").is_some()
}

fn track(found: &Value) -> Option<RemoteTrack> {
    // A track with no picture of its own shows its album's.
    let cover_id = if has_picture(found) {
        text(found, "Id")
    } else if found.get("AlbumPrimaryImageTag").is_some() {
        text(found, "AlbumId")
    } else {
        None
    };
    let artist_name = list(found, "Artists")
        .first()
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| text(found, "AlbumArtist"));
    Some(RemoteTrack {
        track_id: text(found, "Id")?,
        title: text(found, "Name")?,
        artist_name,
        album_name: text(found, "Album"),
        duration_seconds: found
            .get("RunTimeTicks")
            .and_then(Value::as_u64)
            .and_then(|ticks| u32::try_from(ticks / TICKS_PER_SECOND).ok()),
        cover_id,
    })
}

fn album(found: &Value) -> Option<RemoteAlbum> {
    Some(RemoteAlbum {
        album_id: text(found, "Id")?,
        album_name: text(found, "Name")?,
        artist_name: text(found, "AlbumArtist"),
        release_year: small_number(found, "ProductionYear")
            .and_then(|year| u16::try_from(year).ok()),
        track_count: small_number(found, "ChildCount"),
        cover_id: has_picture(found).then(|| text(found, "Id")).flatten(),
    })
}

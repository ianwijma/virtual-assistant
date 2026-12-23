//! A client for an OpenSubsonic server (Navidrome and others). It signs in
//! with a token and a salt, so the password never goes over the wire as text.

use heem_core::ports::PortError;
use md5::{Digest, Md5};
use reqwest::Url;
use serde_json::Value;

use super::remote::{
    API_TIMEOUT, RemoteAlbum, RemoteArtist, RemoteTrack, bad_address, list, page, small_number,
    status_error, text, unreachable,
};
use crate::identity::secrets::new_id;

/// The API version this client speaks.
const API_VERSION: &str = "1.16.1";

/// How many tracks a search returns.
const TRACK_COUNT: &str = "10";

/// How many albums an album search returns.
const ALBUM_COUNT: &str = "5";

/// The login token of a call: the MD5 of the password and the call's salt, as
/// lowercase hex.
pub fn login_token(password: &str, salt: &str) -> String {
    Md5::digest(format!("{password}{salt}"))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// One OpenSubsonic server and the account used on it.
#[derive(Clone)]
pub struct OpenSubsonicClient {
    http: reqwest::Client,
    base_url: String,
    user: String,
    password: String,
}

impl OpenSubsonicClient {
    /// A client for the server at `base_url`.
    pub fn new(
        http: reqwest::Client,
        base_url: &str,
        user: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            user: user.into(),
            password: password.into(),
        }
    }

    /// The address of a call, with the sign-in a call needs. Each call has its
    /// own salt.
    fn url(&self, endpoint: &str, params: &[(&str, &str)]) -> Result<Url, PortError> {
        let mut url =
            Url::parse(&format!("{}/rest/{endpoint}", self.base_url)).map_err(bad_address)?;
        let salt = new_id();
        let token = login_token(&self.password, &salt);
        url.query_pairs_mut()
            .append_pair("u", &self.user)
            .append_pair("t", &token)
            .append_pair("s", &salt)
            .append_pair("v", API_VERSION)
            .append_pair("c", "heem")
            .append_pair("f", "json")
            .extend_pairs(params);
        Ok(url)
    }

    /// Make a call and give the `subsonic-response` it answers with.
    async fn call(&self, endpoint: &str, params: &[(&str, &str)]) -> Result<Value, PortError> {
        let response = self
            .http
            .get(self.url(endpoint, params)?)
            .timeout(API_TIMEOUT)
            .send()
            .await
            .map_err(unreachable)?;
        if !response.status().is_success() {
            return Err(status_error(response.status()));
        }
        let mut body: Value = response.json().await.map_err(unreachable)?;
        let answer = body["subsonic-response"].take();
        if answer["status"] == "ok" {
            return Ok(answer);
        }
        // The server's own text can echo the login: only its error code counts.
        Err(match answer["error"]["code"].as_u64() {
            Some(40 | 41 | 44) => PortError::refused("the server did not accept the login"),
            Some(50) => PortError::refused("this account may not do that"),
            Some(70) => PortError::not_found("the server does not have that"),
            _ => PortError::refused("the server did not accept the request"),
        })
    }

    /// Whether the server answers and accepts the login.
    pub async fn ping(&self) -> Result<(), PortError> {
        self.call("ping", &[]).await.map(|_| ())
    }

    /// Tracks that match a search.
    pub async fn search(&self, query: &str) -> Result<Vec<RemoteTrack>, PortError> {
        let answer = self
            .call(
                "search3",
                &[
                    ("query", query),
                    ("songCount", TRACK_COUNT),
                    ("albumCount", "0"),
                    ("artistCount", "0"),
                ],
            )
            .await?;
        Ok(list(&answer["searchResult3"], "song")
            .iter()
            .filter_map(track)
            .collect())
    }

    /// Albums that match a search.
    pub async fn search_albums(&self, query: &str) -> Result<Vec<RemoteAlbum>, PortError> {
        let answer = self
            .call(
                "search3",
                &[
                    ("query", query),
                    ("albumCount", ALBUM_COUNT),
                    ("songCount", "0"),
                    ("artistCount", "0"),
                ],
            )
            .await?;
        Ok(list(&answer["searchResult3"], "album")
            .iter()
            .filter_map(album)
            .collect())
    }

    /// An album and its tracks.
    pub async fn album_tracks(
        &self,
        album_id: &str,
    ) -> Result<(RemoteAlbum, Vec<RemoteTrack>), PortError> {
        let answer = self.call("getAlbum", &[("id", album_id)]).await?;
        let found = &answer["album"];
        let album = album(found).ok_or_else(|| PortError::not_found("no such album"))?;
        Ok((
            album,
            list(found, "song").iter().filter_map(track).collect(),
        ))
    }

    /// A page of the artists, by the server's own order.
    pub async fn artists(&self, offset: u32, limit: u32) -> Result<Vec<RemoteArtist>, PortError> {
        let answer = self.call("getArtists", &[]).await?;
        let all = list(&answer["artists"], "index")
            .iter()
            .flat_map(|index| list(index, "artist"))
            .filter_map(artist)
            .collect();
        Ok(page(all, offset, limit))
    }

    /// A page of albums: all by name, or the albums of one artist.
    pub async fn albums(
        &self,
        artist_id: Option<&str>,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<RemoteAlbum>, PortError> {
        if let Some(artist_id) = artist_id {
            let answer = self.call("getArtist", &[("id", artist_id)]).await?;
            let all = list(&answer["artist"], "album")
                .iter()
                .filter_map(album)
                .collect();
            return Ok(page(all, offset, limit));
        }
        let answer = self
            .call(
                "getAlbumList2",
                &[
                    ("type", "alphabeticalByName"),
                    ("size", &limit.to_string()),
                    ("offset", &offset.to_string()),
                ],
            )
            .await?;
        Ok(list(&answer["albumList2"], "album")
            .iter()
            .filter_map(album)
            .collect())
    }

    /// The request for the bytes of a track, as they are stored.
    pub fn stream_request(&self, track_id: &str) -> Result<reqwest::Request, PortError> {
        self.get(self.url("stream", &[("id", track_id), ("format", "raw")])?)
    }

    /// The request for a cover picture.
    pub fn cover_request(&self, cover_id: &str) -> Result<reqwest::Request, PortError> {
        self.get(self.url("getCoverArt", &[("id", cover_id), ("size", "300")])?)
    }

    fn get(&self, url: Url) -> Result<reqwest::Request, PortError> {
        self.http.get(url).build().map_err(unreachable)
    }
}

fn track(song: &Value) -> Option<RemoteTrack> {
    Some(RemoteTrack {
        track_id: text(song, "id")?,
        title: text(song, "title")?,
        artist_name: text(song, "artist"),
        album_name: text(song, "album"),
        duration_seconds: small_number(song, "duration"),
        cover_id: text(song, "coverArt"),
    })
}

fn album(found: &Value) -> Option<RemoteAlbum> {
    Some(RemoteAlbum {
        album_id: text(found, "id")?,
        album_name: text(found, "name")?,
        artist_name: text(found, "artist"),
        release_year: small_number(found, "year").and_then(|year| u16::try_from(year).ok()),
        track_count: small_number(found, "songCount"),
        cover_id: text(found, "coverArt"),
    })
}

fn artist(found: &Value) -> Option<RemoteArtist> {
    Some(RemoteArtist {
        artist_id: text(found, "id")?,
        artist_name: text(found, "name")?,
        album_count: small_number(found, "albumCount"),
        cover_id: text(found, "coverArt"),
    })
}

//! Media sources: the music and video servers the household connects, and how a
//! device finds and browses what they hold.
//!
//! An admin connects a source. The secret (a password or an API key) is only
//! ever sent to the server: no reply carries it. A failed request is answered
//! with the refusal the protocol already has, `admin.refused`
//! ([`crate::admin::AdminRefused`]), with a `detail` that says what failed.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// What kind of media source it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MediaSourceKind {
    /// An OpenSubsonic server, for example Navidrome.
    OpenSubsonic,
    /// A Jellyfin server.
    Jellyfin,
    /// YouTube, through an API key.
    #[serde(rename = "youtube")]
    #[ts(rename = "youtube")]
    YouTube,
}

/// What a person asks `media.find` to look for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MediaFindKind {
    /// Tracks.
    Track,
    /// An album, with its tracks.
    Album,
    /// Videos. YouTube only.
    Video,
}

/// A connected source as the admin panel and a device show it. It has no secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaSourceSummary {
    /// The source's opaque id, made by the server.
    pub source_id: String,
    /// What kind of source it is.
    pub source_kind: MediaSourceKind,
    /// The name shown to people and to the assistant.
    pub display_name: String,
    /// The server's address. None for YouTube.
    pub base_url: Option<String>,
    /// The name used to sign in to the server. None for YouTube.
    pub account_name: Option<String>,
}

/// How a device plays a media item. It is only sent in `media.play_ready`:
/// no item, album or artist carries a stream address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum MediaPlayback {
    /// A server URL that streams the track. The Heem server adds the login and
    /// passes the bytes on.
    Stream {
        /// The URL to play.
        stream_url: String,
    },
    /// A YouTube video, played by YouTube's own player.
    #[serde(rename = "youtube")]
    #[ts(rename = "youtube")]
    YouTube {
        /// The video's id.
        video_id: String,
    },
}

/// One track or video found in a source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaItem {
    /// The source it comes from.
    pub source_id: String,
    /// What kind of source it is.
    pub source_kind: MediaSourceKind,
    /// The item's id in the source.
    pub item_id: String,
    /// The title.
    pub title: String,
    /// The artist, or the channel for a video.
    pub artist_name: Option<String>,
    /// The album the track is on.
    pub album_name: Option<String>,
    /// How long it plays, in seconds.
    pub duration_seconds: Option<u32>,
    /// The cover picture. Filled only in replies to a device (browse, and a
    /// device's `media.find`). Always a Heem proxy address
    /// (`/media/cover/{token}`) for a self-hosted source, never an upstream
    /// URL. None in what the assistant's tool gets.
    pub cover_url: Option<String>,
}

/// An album in a source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaAlbum {
    /// The source it comes from.
    pub source_id: String,
    /// What kind of source it is.
    pub source_kind: MediaSourceKind,
    /// The album's id in the source.
    pub album_id: String,
    /// The album's name.
    pub album_name: String,
    /// The artist.
    pub artist_name: Option<String>,
    /// The year it came out.
    pub release_year: Option<u16>,
    /// How many tracks it has.
    pub track_count: Option<u32>,
    /// The cover picture. Filled only in replies to a device, and always a
    /// Heem proxy address (`/media/cover/{token}`) for a self-hosted source,
    /// never an upstream URL. None in what the assistant's tool gets.
    pub cover_url: Option<String>,
}

/// An artist in a source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaArtist {
    /// The source it comes from.
    pub source_id: String,
    /// What kind of source it is.
    pub source_kind: MediaSourceKind,
    /// The artist's id in the source.
    pub artist_id: String,
    /// The artist's name.
    pub artist_name: String,
    /// How many albums the artist has.
    pub album_count: Option<u32>,
    /// The cover picture. Filled only in replies to a device, and always a
    /// Heem proxy address (`/media/cover/{token}`) for a self-hosted source,
    /// never an upstream URL. None in what the assistant's tool gets.
    pub cover_url: Option<String>,
}

// ---------------------------------------------------------------------------
// Admin: connect and manage sources.
// ---------------------------------------------------------------------------

/// Admin to server: list the connected sources.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct MediaSourcesList {}

impl Message for MediaSourcesList {
    const TYPE: &'static str = "media.sources.list";
}

/// Server to admin: the connected sources.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaSourcesListed {
    /// The sources.
    pub sources: Vec<MediaSourceSummary>,
}

impl Message for MediaSourcesListed {
    const TYPE: &'static str = "media.sources.listed";
}

/// Admin to server: connect a source. The server tests the connection first.
/// When the test fails, the reply is `media.source.tested` with `works: false`
/// and nothing is stored.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaSourceConnect {
    /// What kind of source it is.
    pub source_kind: MediaSourceKind,
    /// The name shown to people and to the assistant.
    pub display_name: String,
    /// The server's address. None for YouTube.
    pub base_url: Option<String>,
    /// The name to sign in with. None for YouTube.
    pub account_name: Option<String>,
    /// The password, or the API key for YouTube. Sent to the server only.
    pub secret: String,
}

impl std::fmt::Debug for MediaSourceConnect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaSourceConnect")
            .field("source_kind", &self.source_kind)
            .field("display_name", &self.display_name)
            // An address can hold a login (`user:password@host`).
            .field("base_url", &self.base_url.as_ref().map(|_| ".."))
            .field("account_name", &self.account_name)
            .field("secret", &"..")
            .finish()
    }
}

impl Message for MediaSourceConnect {
    const TYPE: &'static str = "media.source.connect";
}

/// Server to admin: the source is connected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaSourceConnected {
    /// The new source.
    pub source: MediaSourceSummary,
}

impl Message for MediaSourceConnected {
    const TYPE: &'static str = "media.source.connected";
}

/// Admin to server: test the connection to a connected source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaSourceTest {
    /// The source to test.
    pub source_id: String,
}

impl Message for MediaSourceTest {
    const TYPE: &'static str = "media.source.test";
}

/// Server to admin: the result of a connection test.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaSourceTested {
    /// The source that was tested. None: a source that was never stored.
    pub source_id: Option<String>,
    /// Whether the connection works.
    pub works: bool,
    /// What went wrong, when it does not work.
    pub detail: Option<String>,
}

impl Message for MediaSourceTested {
    const TYPE: &'static str = "media.source.tested";
}

/// Admin to server: remove a source and its secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaSourceRemove {
    /// The source to remove.
    pub source_id: String,
}

impl Message for MediaSourceRemove {
    const TYPE: &'static str = "media.source.remove";
}

/// Server to admin: the source is removed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaSourceRemoved {
    /// The source that was removed.
    pub source_id: String,
}

impl Message for MediaSourceRemoved {
    const TYPE: &'static str = "media.source.removed";
}

// ---------------------------------------------------------------------------
// Device: find and browse. Any signed-in device; the whole household may use a
// source.
// ---------------------------------------------------------------------------

/// Device to server: find tracks, an album or videos.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaFind {
    /// What to look for.
    pub query: String,
    /// Whether to look for tracks, an album or videos.
    pub find_kind: MediaFindKind,
    /// The source to look in. None: every source that fits.
    pub source_id: Option<String>,
}

impl Message for MediaFind {
    const TYPE: &'static str = "media.find";
}

/// Server to device: what was found. For an album: the best matching album and
/// its tracks in `items`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaFound {
    /// What was looked for.
    pub query: String,
    /// Whether tracks, an album or videos were looked for.
    pub find_kind: MediaFindKind,
    /// The best matching album. Only for an album search.
    pub album: Option<MediaAlbum>,
    /// The tracks or videos found.
    pub items: Vec<MediaItem>,
}

impl Message for MediaFound {
    const TYPE: &'static str = "media.found";
}

/// Device to server: get what is needed to play one item. The server makes a
/// short-lived play token for a self-hosted source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaPlay {
    /// The source the item comes from.
    pub source_id: String,
    /// The item's id in the source.
    pub item_id: String,
}

impl Message for MediaPlay {
    const TYPE: &'static str = "media.play";
}

/// Server to device: how to play the item. For YouTube the video id is the
/// item id and no token is made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaPlayReady {
    /// The source the item comes from.
    pub source_id: String,
    /// The item's id in the source.
    pub item_id: String,
    /// How to play it.
    pub playback: MediaPlayback,
    /// The cover picture, as a Heem proxy address. None for YouTube.
    pub cover_url: Option<String>,
}

impl Message for MediaPlayReady {
    const TYPE: &'static str = "media.play_ready";
}

/// Device to server: list the sources that can be browsed (not YouTube).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct MediaBrowseSources {}

impl Message for MediaBrowseSources {
    const TYPE: &'static str = "media.browse.sources";
}

/// Server to device: the sources that can be browsed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaBrowseSourcesListed {
    /// The OpenSubsonic and Jellyfin sources.
    pub sources: Vec<MediaSourceSummary>,
}

impl Message for MediaBrowseSourcesListed {
    const TYPE: &'static str = "media.browse.sources_listed";
}

/// Device to server: list the artists of a source. The server caps `limit` at 100.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaBrowseArtists {
    /// The source to browse.
    pub source_id: String,
    /// How many artists to skip.
    pub offset: u32,
    /// How many artists to return.
    pub limit: u32,
}

impl Message for MediaBrowseArtists {
    const TYPE: &'static str = "media.browse.artists";
}

/// Server to device: a page of artists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaArtistsListed {
    /// The source that was browsed.
    pub source_id: String,
    /// How many artists were skipped.
    pub offset: u32,
    /// The artists.
    pub artists: Vec<MediaArtist>,
}

impl Message for MediaArtistsListed {
    const TYPE: &'static str = "media.browse.artists_listed";
}

/// Device to server: list the albums of a source, or of one artist. The server
/// caps `limit` at 100.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaBrowseAlbums {
    /// The source to browse.
    pub source_id: String,
    /// The artist. None: every album, by name.
    pub artist_id: Option<String>,
    /// How many albums to skip.
    pub offset: u32,
    /// How many albums to return.
    pub limit: u32,
}

impl Message for MediaBrowseAlbums {
    const TYPE: &'static str = "media.browse.albums";
}

/// Server to device: a page of albums.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaAlbumsListed {
    /// The source that was browsed.
    pub source_id: String,
    /// The artist that was asked for, if any.
    pub artist_id: Option<String>,
    /// How many albums were skipped.
    pub offset: u32,
    /// The albums.
    pub albums: Vec<MediaAlbum>,
}

impl Message for MediaAlbumsListed {
    const TYPE: &'static str = "media.browse.albums_listed";
}

/// Device to server: list the tracks of an album.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaBrowseAlbumTracks {
    /// The source to browse.
    pub source_id: String,
    /// The album.
    pub album_id: String,
}

impl Message for MediaBrowseAlbumTracks {
    const TYPE: &'static str = "media.browse.album_tracks";
}

/// Server to device: the tracks of an album.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MediaAlbumTracksListed {
    /// The source that was browsed.
    pub source_id: String,
    /// The album.
    pub album: MediaAlbum,
    /// The album's tracks.
    pub items: Vec<MediaItem>,
}

impl Message for MediaAlbumTracksListed {
    const TYPE: &'static str = "media.browse.album_tracks_listed";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_debug_of_a_connect_hides_the_address_and_the_secret() {
        let connect = MediaSourceConnect {
            source_kind: MediaSourceKind::Jellyfin,
            display_name: "Home".to_owned(),
            base_url: Some("http://ian:hunter2@host".to_owned()),
            account_name: Some("ian".to_owned()),
            secret: "s3cret".to_owned(),
        };
        let shown = format!("{connect:?}");
        assert!(!shown.contains("hunter2") && !shown.contains("s3cret"));
    }

    #[test]
    fn playback_has_a_type_tag() {
        let stream = MediaPlayback::Stream {
            stream_url: "/media/stream/abc".to_owned(),
        };
        let json = serde_json::to_value(&stream).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"type": "stream", "stream_url": "/media/stream/abc"})
        );
        let video = MediaPlayback::YouTube {
            video_id: "xyz".to_owned(),
        };
        let json = serde_json::to_value(&video).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"type": "youtube", "video_id": "xyz"})
        );
        assert_eq!(
            serde_json::from_value::<MediaPlayback>(json).unwrap(),
            video
        );
    }
}

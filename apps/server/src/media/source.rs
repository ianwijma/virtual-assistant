//! One connected source, whatever its kind.

use heem_core::ports::PortError;
use heem_protocol::media::MediaItem;

use super::jellyfin::JellyfinClient;
use super::opensubsonic::OpenSubsonicClient;
use super::remote::{RemoteAlbum, RemoteArtist, RemoteTrack};
use super::youtube::YouTubeClient;

/// The client of a connected source.
pub enum SourceClient {
    OpenSubsonic(OpenSubsonicClient),
    Jellyfin(JellyfinClient),
    YouTube(YouTubeClient),
}

fn music_server_only() -> PortError {
    PortError::refused("only a music server has tracks and albums")
}

impl SourceClient {
    /// Whether the source answers and accepts its login.
    pub async fn ping(&self) -> Result<(), PortError> {
        match self {
            Self::OpenSubsonic(client) => client.ping().await,
            Self::Jellyfin(client) => client.ping().await,
            Self::YouTube(client) => client.ping().await,
        }
    }

    /// Videos that match a search, as items of the source `source_id`.
    pub async fn search_videos(
        &self,
        source_id: &str,
        query: &str,
    ) -> Result<Vec<MediaItem>, PortError> {
        match self {
            Self::YouTube(client) => client.search(source_id, query).await,
            Self::OpenSubsonic(_) | Self::Jellyfin(_) => {
                Err(PortError::refused("only YouTube has videos"))
            }
        }
    }

    pub async fn search(&self, query: &str) -> Result<Vec<RemoteTrack>, PortError> {
        match self {
            Self::OpenSubsonic(client) => client.search(query).await,
            Self::Jellyfin(client) => client.search(query).await,
            Self::YouTube(_) => Err(music_server_only()),
        }
    }

    pub async fn search_albums(&self, query: &str) -> Result<Vec<RemoteAlbum>, PortError> {
        match self {
            Self::OpenSubsonic(client) => client.search_albums(query).await,
            Self::Jellyfin(client) => client.search_albums(query).await,
            Self::YouTube(_) => Err(music_server_only()),
        }
    }

    pub async fn album_tracks(
        &self,
        album_id: &str,
    ) -> Result<(RemoteAlbum, Vec<RemoteTrack>), PortError> {
        match self {
            Self::OpenSubsonic(client) => client.album_tracks(album_id).await,
            Self::Jellyfin(client) => client.album_tracks(album_id).await,
            Self::YouTube(_) => Err(music_server_only()),
        }
    }

    pub async fn artists(&self, offset: u32, limit: u32) -> Result<Vec<RemoteArtist>, PortError> {
        match self {
            Self::OpenSubsonic(client) => client.artists(offset, limit).await,
            Self::Jellyfin(client) => client.artists(offset, limit).await,
            Self::YouTube(_) => Err(music_server_only()),
        }
    }

    pub async fn albums(
        &self,
        artist_id: Option<&str>,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<RemoteAlbum>, PortError> {
        match self {
            Self::OpenSubsonic(client) => client.albums(artist_id, offset, limit).await,
            Self::Jellyfin(client) => client.albums(artist_id, offset, limit).await,
            Self::YouTube(_) => Err(music_server_only()),
        }
    }

    /// The request for the bytes of a track.
    pub fn stream_request(&self, track_id: &str) -> Result<reqwest::Request, PortError> {
        match self {
            Self::OpenSubsonic(client) => client.stream_request(track_id),
            Self::Jellyfin(client) => client.stream_request(track_id),
            Self::YouTube(_) => Err(music_server_only()),
        }
    }

    /// The request for a cover picture.
    pub fn cover_request(&self, cover_id: &str) -> Result<reqwest::Request, PortError> {
        match self {
            Self::OpenSubsonic(client) => client.cover_request(cover_id),
            Self::Jellyfin(client) => client.cover_request(cover_id),
            Self::YouTube(client) => client.cover_request(cover_id),
        }
    }
}

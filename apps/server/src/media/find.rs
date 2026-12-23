//! Finding and browsing: what a device asks of the connected sources. Any
//! signed-in device may ask. The whole household uses every source.

use futures::future::join_all;
use heem_core::ports::PortError;
use heem_core::ports::media::{MediaLibrary, MediaSearch};
use heem_core::ports::permission::Actor;
use heem_core::ports::tool::ToolContext;
use heem_protocol::Envelope;
use heem_protocol::media::{
    MediaAlbum, MediaAlbumTracksListed, MediaAlbumsListed, MediaArtist, MediaArtistsListed,
    MediaBrowseAlbumTracks, MediaBrowseAlbums, MediaBrowseArtists, MediaBrowseSources,
    MediaBrowseSourcesListed, MediaFind, MediaFindKind, MediaFound, MediaItem, MediaPlay,
    MediaPlayReady, MediaPlayback, MediaSourceKind, MediaSourceSummary,
};

use super::play_tokens::PlayKind;
use super::remote::{RemoteAlbum, RemoteArtist, RemoteTrack};
use super::source::SourceClient;
use super::{MediaService, MediaSourceRecord, Refusal};

/// The most a browse call returns at once.
const MAX_PAGE: u32 = 100;

/// What one source found.
type SourceFound = (Option<MediaAlbum>, Vec<MediaItem>);

impl MediaService {
    pub(super) async fn handle_device(
        &self,
        actor: &Actor,
        with_screen: bool,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "media.find" => {
                if let Some(message) = self.decode::<MediaFind>(envelope) {
                    let request = MediaSearch {
                        query: message.query,
                        find_kind: message.find_kind,
                        source_id: message.source_id,
                        with_screen,
                    };
                    match self.search(request, true).await {
                        Ok(found) => self.reply(actor, re, &found),
                        Err(error) => self.refuse(actor, re, error.into()),
                    }
                }
            }
            "media.play" => {
                if let Some(message) = self.decode::<MediaPlay>(envelope) {
                    match self.play(message, with_screen) {
                        Ok(ready) => self.reply(actor, re, &ready),
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            "media.browse.sources" => {
                if self.decode::<MediaBrowseSources>(envelope).is_some() {
                    match self.summaries(|kind| kind != MediaSourceKind::YouTube) {
                        Ok(sources) => {
                            self.reply(actor, re, &MediaBrowseSourcesListed { sources });
                        }
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            "media.browse.artists" => {
                if let Some(message) = self.decode::<MediaBrowseArtists>(envelope) {
                    match self.browse_artists(message).await {
                        Ok(listed) => self.reply(actor, re, &listed),
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            "media.browse.albums" => {
                if let Some(message) = self.decode::<MediaBrowseAlbums>(envelope) {
                    match self.browse_albums(message).await {
                        Ok(listed) => self.reply(actor, re, &listed),
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            "media.browse.album_tracks" => {
                if let Some(message) = self.decode::<MediaBrowseAlbumTracks>(envelope) {
                    match self.browse_album_tracks(message).await {
                        Ok(listed) => self.reply(actor, re, &listed),
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// How a device plays one item. A music server gets a play token for the
    /// stream and one for the cover. YouTube plays by the video id, with no token,
    /// and only on a device with a screen.
    fn play(&self, message: MediaPlay, with_screen: bool) -> Result<MediaPlayReady, Refusal> {
        let record = self
            .store
            .get(&message.source_id)?
            .ok_or_else(Refusal::not_found)?;
        // An id goes into the address of a call: refuse one of the wrong shape
        // before a token is made.
        if record.summary.source_kind == MediaSourceKind::Jellyfin
            && !super::jellyfin::valid_id(&message.item_id)
        {
            return Err(Refusal::invalid("not a valid item id"));
        }
        if record.summary.source_kind == MediaSourceKind::YouTube {
            if !with_screen {
                return Err(Refusal::invalid(
                    "YouTube plays only on a device with a screen",
                ));
            }
            if !super::youtube::valid_video_id(&message.item_id) {
                return Err(Refusal::invalid("not a valid YouTube video id"));
            }
        }
        let (playback, cover_url) = match record.summary.source_kind {
            MediaSourceKind::YouTube => (
                MediaPlayback::YouTube {
                    video_id: message.item_id.clone(),
                },
                None,
            ),
            MediaSourceKind::OpenSubsonic | MediaSourceKind::Jellyfin => {
                let token =
                    self.play_tokens
                        .issue(&message.source_id, &message.item_id, PlayKind::Stream);
                // The item's own id asks the server for its cover: a track has no
                // separate cover id here.
                (
                    MediaPlayback::Stream {
                        stream_url: format!("/media/stream/{token}"),
                    },
                    self.cover_url(&message.source_id, Some(&message.item_id), true),
                )
            }
        };
        Ok(MediaPlayReady {
            source_id: message.source_id,
            item_id: message.item_id,
            playback,
            cover_url,
        })
    }

    /// Find tracks or videos, or an album with its tracks, in the sources that
    /// fit. `for_device`: the items get cover addresses of this server. The
    /// assistant's tool gets none, and no play token is made.
    pub(super) async fn search(
        &self,
        request: MediaSearch,
        for_device: bool,
    ) -> Result<MediaFound, PortError> {
        let records = self.store.list()?;
        if let Some(source_id) = &request.source_id
            && !records
                .iter()
                .any(|record| &record.summary.source_id == source_id)
        {
            return Err(PortError::not_found("no such media source"));
        }
        // Tracks and albums are in the music servers, videos only in YouTube,
        // and only for a device with a screen.
        let fits = |kind: MediaSourceKind| match request.find_kind {
            MediaFindKind::Track | MediaFindKind::Album => kind != MediaSourceKind::YouTube,
            MediaFindKind::Video => kind == MediaSourceKind::YouTube && request.with_screen,
        };
        let selected: Vec<&MediaSourceRecord> = records
            .iter()
            .filter(|record| {
                fits(record.summary.source_kind)
                    && request
                        .source_id
                        .as_ref()
                        .is_none_or(|source_id| source_id == &record.summary.source_id)
            })
            .collect();
        let results = join_all(
            selected
                .iter()
                .map(|record| self.search_source(record, &request, for_device)),
        )
        .await;

        let mut found = MediaFound {
            query: request.query.clone(),
            find_kind: request.find_kind,
            album: None,
            items: Vec::new(),
        };
        let mut first_error = None;
        let mut failed = 0;
        for (record, result) in selected.iter().zip(results) {
            match result {
                Ok((album, items)) => {
                    if request.find_kind != MediaFindKind::Album {
                        found.items.extend(items);
                    } else if found.album.is_none() {
                        // An album search gives the album of the first source that has one.
                        found.album = album;
                        found.items = items;
                    }
                }
                Err(error) => {
                    tracing::warn!(
                        "media source {} cannot search: {}",
                        record.summary.source_id,
                        error.message
                    );
                    failed += 1;
                    first_error.get_or_insert(error);
                }
            }
        }
        match first_error {
            Some(error) if failed == selected.len() => Err(error),
            _ => Ok(found),
        }
    }

    async fn search_source(
        &self,
        record: &MediaSourceRecord,
        request: &MediaSearch,
        for_device: bool,
    ) -> Result<SourceFound, PortError> {
        let summary = &record.summary;
        let client = self.client_for(record)?;
        match request.find_kind {
            MediaFindKind::Video => {
                let mut videos = client
                    .search_videos(&summary.source_id, &request.query)
                    .await?;
                // The thumbnail goes through this server's cover route, by the
                // video id.
                for video in &mut videos {
                    video.cover_url = super::youtube::valid_video_id(&video.item_id)
                        .then(|| {
                            self.cover_url(&summary.source_id, Some(&video.item_id), for_device)
                        })
                        .flatten();
                }
                Ok((None, videos))
            }
            MediaFindKind::Track => {
                let tracks = client.search(&request.query).await?;
                Ok((None, self.items(summary, &tracks, for_device)))
            }
            MediaFindKind::Album => {
                let Some(best) = client
                    .search_albums(&request.query)
                    .await?
                    .into_iter()
                    .next()
                else {
                    return Ok((None, Vec::new()));
                };
                let (album, tracks) = client.album_tracks(&best.album_id).await?;
                Ok((
                    Some(self.album(summary, &album, for_device)),
                    self.items(summary, &tracks, for_device),
                ))
            }
        }
    }

    /// The record of a source a device may browse, and its client.
    fn browsable(&self, source_id: &str) -> Result<(MediaSourceRecord, SourceClient), Refusal> {
        let record = self.store.get(source_id)?.ok_or_else(Refusal::not_found)?;
        if record.summary.source_kind == MediaSourceKind::YouTube {
            return Err(Refusal::invalid("YouTube cannot be browsed"));
        }
        let client = self.client_for(&record)?;
        Ok((record, client))
    }

    async fn browse_artists(
        &self,
        message: MediaBrowseArtists,
    ) -> Result<MediaArtistsListed, Refusal> {
        let (record, client) = self.browsable(&message.source_id)?;
        let artists = client
            .artists(message.offset, message.limit.min(MAX_PAGE))
            .await?;
        Ok(MediaArtistsListed {
            source_id: message.source_id,
            offset: message.offset,
            artists: artists
                .iter()
                .map(|artist| self.artist(&record.summary, artist, true))
                .collect(),
        })
    }

    async fn browse_albums(
        &self,
        message: MediaBrowseAlbums,
    ) -> Result<MediaAlbumsListed, Refusal> {
        let (record, client) = self.browsable(&message.source_id)?;
        let albums = client
            .albums(
                message.artist_id.as_deref(),
                message.offset,
                message.limit.min(MAX_PAGE),
            )
            .await?;
        Ok(MediaAlbumsListed {
            source_id: message.source_id,
            artist_id: message.artist_id,
            offset: message.offset,
            albums: albums
                .iter()
                .map(|album| self.album(&record.summary, album, true))
                .collect(),
        })
    }

    async fn browse_album_tracks(
        &self,
        message: MediaBrowseAlbumTracks,
    ) -> Result<MediaAlbumTracksListed, Refusal> {
        let (record, client) = self.browsable(&message.source_id)?;
        let (album, tracks) = client.album_tracks(&message.album_id).await?;
        Ok(MediaAlbumTracksListed {
            source_id: message.source_id,
            album: self.album(&record.summary, &album, true),
            items: self.items(&record.summary, &tracks, true),
        })
    }

    /// The address of a cover on this server, when there is one and the reply
    /// goes to a device. The assistant's tool never gets one.
    fn cover_url(
        &self,
        source_id: &str,
        cover_id: Option<&str>,
        for_device: bool,
    ) -> Option<String> {
        if !for_device {
            return None;
        }
        let token = self
            .play_tokens
            .issue(source_id, cover_id?, PlayKind::Cover);
        Some(format!("/media/cover/{token}"))
    }

    fn items(
        &self,
        summary: &MediaSourceSummary,
        tracks: &[RemoteTrack],
        for_device: bool,
    ) -> Vec<MediaItem> {
        tracks
            .iter()
            .map(|track| MediaItem {
                source_id: summary.source_id.clone(),
                source_kind: summary.source_kind,
                item_id: track.track_id.clone(),
                title: track.title.clone(),
                artist_name: track.artist_name.clone(),
                album_name: track.album_name.clone(),
                duration_seconds: track.duration_seconds,
                cover_url: self.cover_url(
                    &summary.source_id,
                    track.cover_id.as_deref(),
                    for_device,
                ),
            })
            .collect()
    }

    fn album(
        &self,
        summary: &MediaSourceSummary,
        album: &RemoteAlbum,
        for_device: bool,
    ) -> MediaAlbum {
        MediaAlbum {
            source_id: summary.source_id.clone(),
            source_kind: summary.source_kind,
            album_id: album.album_id.clone(),
            album_name: album.album_name.clone(),
            artist_name: album.artist_name.clone(),
            release_year: album.release_year,
            track_count: album.track_count,
            cover_url: self.cover_url(&summary.source_id, album.cover_id.as_deref(), for_device),
        }
    }

    fn artist(
        &self,
        summary: &MediaSourceSummary,
        artist: &RemoteArtist,
        for_device: bool,
    ) -> MediaArtist {
        MediaArtist {
            source_id: summary.source_id.clone(),
            source_kind: summary.source_kind,
            artist_id: artist.artist_id.clone(),
            artist_name: artist.artist_name.clone(),
            album_count: artist.album_count,
            cover_url: self.cover_url(&summary.source_id, artist.cover_id.as_deref(), for_device),
        }
    }
}

#[async_trait::async_trait]
impl MediaLibrary for MediaService {
    async fn find(
        &self,
        _ctx: &ToolContext,
        request: MediaSearch,
    ) -> Result<MediaFound, PortError> {
        // The result goes to the model: no play token and no cover address.
        self.search(request, false).await
    }
}

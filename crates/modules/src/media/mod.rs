//! The tool `media.find`.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::media::{MediaFindKind, MediaFound, MediaLibrary, MediaSearch};
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_protocol::media::MediaSourceKind;
use heem_protocol::session::Capabilities;
use serde_json::json;

/// How many tracks or videos the model gets for a track or video search.
const MAX_ITEMS: usize = 10;

/// The tool `media.find`, built on the [`MediaLibrary`] port.
///
/// It finds tracks or videos, or one album with its tracks. The result holds the
/// items a device can play. A media player card is made from them elsewhere.
pub struct FindMedia {
    library: Arc<dyn MediaLibrary>,
}

impl FindMedia {
    /// A tool that finds media in this library.
    pub fn new(library: Arc<dyn MediaLibrary>) -> Self {
        Self { library }
    }
}

/// The tools of the media module.
pub fn tools(library: Arc<dyn MediaLibrary>) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(FindMedia::new(library))]
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for FindMedia {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "media.find".to_string(),
            module: "media".to_string(),
            description: "Find music or videos to play in the household's media sources. \
                Use find_kind \"album\" when the person asks for an album: it returns \
                that album and all its tracks. Use \"video\" for videos, which need a \
                screen. Use \"track\" otherwise. Finding plays nothing: on a device with a \
                screen, show a card with a MediaPlayer that holds the items to play, \
                unchanged: every track that is asked for, or one video. It starts by itself."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "What to look for, for example a title, an artist or an album."
                    },
                    "find_kind": {
                        "type": "string",
                        "enum": ["track", "album", "video"],
                        "default": "track",
                        "description": "Whether to look for tracks, an album or videos."
                    },
                    "source_id": {
                        "type": "string",
                        "description": "Only look in this source. Leave out to look in all."
                    }
                },
                "required": ["query"]
            }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        let query = args["query"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `query` is missing"))?
            .to_string();
        let find_kind = match args["find_kind"].as_str() {
            None | Some("track") => MediaFindKind::Track,
            Some("album") => MediaFindKind::Album,
            Some("video") => MediaFindKind::Video,
            Some(other) => {
                return Err(PortError::other(format!(
                    "the argument `find_kind` is {other}; it must be track, album or video"
                )));
            }
        };
        let source_id = args["source_id"].as_str().map(str::to_string);
        let with_screen = ctx.capabilities.screen;

        // Videos need a screen: without one there is nothing to find.
        if find_kind == MediaFindKind::Video && !with_screen {
            let nothing = MediaFound {
                query,
                find_kind,
                album: None,
                items: Vec::new(),
            };
            return Ok(for_the_model(&nothing));
        }

        let mut found = self
            .library
            .find(
                ctx,
                MediaSearch {
                    query,
                    find_kind,
                    source_id,
                    with_screen,
                },
            )
            .await
            .map_err(|error| {
                // The detail may name a server address. The model gets a fixed text.
                tracing::warn!(?error, "media.find failed");
                PortError::other("the media source could not be searched")
            })?;
        if find_kind != MediaFindKind::Album {
            found.items.truncate(MAX_ITEMS);
        }
        Ok(for_the_model(&found))
    }

    fn fits_device(&self, capabilities: &Capabilities) -> bool {
        capabilities.media
    }

    /// Titles and names come from a media server, outside the house.
    fn result_comes_from_outside(&self) -> bool {
        true
    }
}

/// What the model reads. The items have exactly the shape the media player card
/// takes (`MediaPlayer` in packages/ui/src/a2ui/cards/schemas.ts), so that the
/// model copies them as they are. What is not known is left out.
fn for_the_model(found: &MediaFound) -> serde_json::Value {
    let items: Vec<_> = found
        .items
        .iter()
        .map(|item| {
            // Only YouTube has videos.
            let media_kind = match item.source_kind {
                MediaSourceKind::YouTube => "video",
                MediaSourceKind::OpenSubsonic | MediaSourceKind::Jellyfin => "audio",
            };
            let mut card_item = json!({
                "source_id": item.source_id,
                "item_id": item.item_id,
                "title": item.title,
                "media_kind": media_kind,
            });
            if let Some(artist_name) = &item.artist_name {
                card_item["artist_name"] = json!(artist_name);
            }
            if let Some(album_name) = &item.album_name {
                card_item["album_name"] = json!(album_name);
            }
            if let Some(duration_seconds) = item.duration_seconds {
                card_item["duration_seconds"] = json!(duration_seconds);
            }
            card_item
        })
        .collect();
    json!({
        "query": found.query,
        "find_kind": found.find_kind,
        "album": found.album,
        "items": items,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_core::ports::media::MediaItem;
    use heem_core::ports::permission::{Actor, Role};
    use heem_protocol::ids::{AssistantId, DeviceId, PersonId};

    use super::*;

    #[derive(Default)]
    struct FakeLibrary {
        requests: Mutex<Vec<MediaSearch>>,
    }

    #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
    #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
    impl MediaLibrary for FakeLibrary {
        async fn find(
            &self,
            _ctx: &ToolContext,
            request: MediaSearch,
        ) -> Result<MediaFound, PortError> {
            self.requests.lock().unwrap().push(request.clone());
            let items = (0..12)
                .map(|number| MediaItem {
                    source_id: "source-1".to_string(),
                    source_kind: MediaSourceKind::OpenSubsonic,
                    item_id: format!("track-{number}"),
                    title: format!("Song {number}"),
                    artist_name: Some("Artist".to_string()),
                    album_name: Some("Album".to_string()),
                    duration_seconds: Some(180),
                    cover_url: None,
                })
                .collect();
            Ok(MediaFound {
                query: request.query,
                find_kind: request.find_kind,
                album: None,
                items,
            })
        }
    }

    fn context(media: bool, screen: bool) -> ToolContext {
        ToolContext {
            actor: Actor {
                device: DeviceId("device-1".to_string()),
                person: Some(PersonId("person-1".to_string())),
                role: Some(Role::Member),
            },
            assistant: AssistantId("assistant-1".to_string()),
            capabilities: Capabilities {
                media,
                screen,
                ..Capabilities::default()
            },
        }
    }

    #[test]
    fn the_tool_finds_tracks_and_passes_the_screen_on() {
        let library = Arc::new(FakeLibrary::default());
        let tool = FindMedia::new(library.clone());
        let result =
            block_on(tool.call(&context(true, false), json!({ "query": "blue" }))).unwrap();

        let requests = library.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].query, "blue");
        assert_eq!(requests[0].find_kind, MediaFindKind::Track);
        assert!(!requests[0].with_screen);
        assert_eq!(result["items"].as_array().unwrap().len(), MAX_ITEMS);
        // Exactly what the media player card takes.
        assert_eq!(
            result["items"][0],
            json!({
                "source_id": "source-1",
                "item_id": "track-0",
                "title": "Song 0",
                "media_kind": "audio",
                "artist_name": "Artist",
                "album_name": "Album",
                "duration_seconds": 180,
            })
        );
    }

    #[test]
    fn a_video_search_without_a_screen_finds_nothing() {
        let library = Arc::new(FakeLibrary::default());
        let tool = FindMedia::new(library.clone());
        let args = json!({ "query": "cats", "find_kind": "video" });
        let result = block_on(tool.call(&context(true, false), args)).unwrap();

        assert!(result["items"].as_array().unwrap().is_empty());
        assert!(library.requests.lock().unwrap().is_empty());
    }

    struct FailingLibrary;

    #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
    #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
    impl MediaLibrary for FailingLibrary {
        async fn find(
            &self,
            _ctx: &ToolContext,
            _request: MediaSearch,
        ) -> Result<MediaFound, PortError> {
            Err(PortError::other("GET http://nas/rest?p=secret failed"))
        }
    }

    #[test]
    fn a_library_error_reaches_the_model_as_a_fixed_text() {
        let tool = FindMedia::new(Arc::new(FailingLibrary));
        let error =
            block_on(tool.call(&context(true, false), json!({ "query": "blue" }))).unwrap_err();
        assert_eq!(error.message, "the media source could not be searched");
        assert!(tool.result_comes_from_outside());
    }

    #[test]
    fn the_tool_only_fits_a_device_that_plays_media() {
        let tool = FindMedia::new(Arc::new(FakeLibrary::default()));
        assert!(!tool.fits_device(&context(false, true).capabilities));
        assert!(tool.fits_device(&context(true, false).capabilities));
    }
}

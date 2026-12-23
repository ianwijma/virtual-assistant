//! Media sources, such as a music server or YouTube. The media module of the
//! server fills it in.
//!
//! Browsing a source is done by device messages the server handles itself. It is
//! not part of this port.

pub use heem_protocol::media::{MediaAlbum, MediaFindKind, MediaFound, MediaItem};

use super::tool::ToolContext;
use super::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// What to look for in the media sources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaSearch {
    /// What to look for.
    pub query: String,
    /// Whether to look for tracks, an album or videos.
    pub find_kind: MediaFindKind,
    /// The source to look in. None: every source that fits.
    pub source_id: Option<String>,
    /// The device has a screen. YouTube is only searched when it has.
    pub with_screen: bool,
}

/// The connected media sources.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait MediaLibrary: SendOutsideWasm + SyncOutsideWasm {
    /// Find tracks, an album with its tracks, or videos. The result goes to the
    /// model, so it holds no play token and no stream or cover address:
    /// `cover_url` is always None.
    async fn find(&self, ctx: &ToolContext, request: MediaSearch) -> Result<MediaFound, PortError>;
}

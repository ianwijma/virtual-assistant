//! Media sources: the music servers and the YouTube key an admin connects, the
//! search and browsing devices do on them, and the stream address that passes
//! the bytes on.
//!
//! Secrets are only in the vault. A device never sees a login: for a music
//! server it gets an address of this server with a play token in it.

mod admin;
mod find;
mod jellyfin;
mod opensubsonic;
mod play_tokens;
mod remote;
pub mod route;
mod source;
mod store;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod youtube;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_core::ports::permission::Actor;
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::admin::{AdminRefused, AdminRefusedReason};
use heem_protocol::media::MediaSourceKind;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};

use crate::connection::Registry;
use crate::vault::Vault;
pub(crate) use admin::is_plain_http_address;
use play_tokens::PlayTokens;
use source::SourceClient;
#[cfg(test)]
pub use store::InMemoryMediaSourceStore;
pub use store::{MediaSourceRecord, MediaSourceStore, SqliteMediaSourceStore};

/// How long a connection to a source may take to open.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The vault name of a source's secret: the password of an OpenSubsonic
/// server, the access token of a Jellyfin server or the YouTube key.
pub fn secret_name(source_id: &str, source_kind: MediaSourceKind) -> String {
    let part = match source_kind {
        MediaSourceKind::OpenSubsonic => "password",
        MediaSourceKind::Jellyfin => "access_token",
        MediaSourceKind::YouTube => "api_key",
    };
    format!("media.source.{source_id}.{part}")
}

/// See [`MediaService::new`].
#[cfg(debug_assertions)]
pub(crate) const TEST_YOUTUBE_URL_VARIABLE: &str = "HEEM_TEST_YOUTUBE_URL";

/// The connected media sources.
pub struct MediaService {
    store: Arc<dyn MediaSourceStore>,
    vault: Vault,
    /// Where replies to devices go.
    registry: Arc<Registry>,
    http: reqwest::Client,
    play_tokens: PlayTokens,
    ids: Mutex<MessageIds>,
    youtube_base_url: String,
    /// Held while a source's row and secret are stored or removed, so that the
    /// two never come apart.
    storing: tokio::sync::Mutex<()>,
}

impl MediaService {
    /// A service over a store of sources. `registry` is where replies go.
    ///
    /// Panics when the HTTP client cannot be built, as `reqwest::Client::new`
    /// does. A default client would follow redirects.
    pub fn new(store: Arc<dyn MediaSourceStore>, vault: Vault, registry: Arc<Registry>) -> Self {
        // No total timeout: a stream may run for hours.
        // A redirect is not followed and no `Referer` is sent: both could carry
        // a login to another address.
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .referer(false);
        let youtube_base_url = youtube::API_BASE_URL.to_owned();
        // For the drives of `scripts/`: a stand-in for YouTube's search on this
        // machine, reached without a proxy. A release build does not read it.
        #[cfg(debug_assertions)]
        let (http, youtube_base_url) =
            match crate::conversation::providers::test_address(TEST_YOUTUBE_URL_VARIABLE) {
                Ok(Some(address)) => (http.no_proxy(), address),
                _ => (http, youtube_base_url),
            };
        let http = http
            .build()
            .expect("the HTTP client of the media sources cannot be built");
        Self {
            store,
            vault,
            registry,
            http,
            play_tokens: PlayTokens::default(),
            ids: Mutex::new(MessageIds::new()),
            youtube_base_url,
            storing: tokio::sync::Mutex::default(),
        }
    }

    /// Ask another address for YouTube's API. A test gives its fake server.
    pub fn with_youtube_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.youtube_base_url = base_url.into();
        self
    }

    /// YouTube's client with this key. A stand-in for its search never gets
    /// the real key.
    fn youtube_client(&self, api_key: &str) -> youtube::YouTubeClient {
        #[cfg(debug_assertions)]
        let api_key = match crate::conversation::providers::test_address(TEST_YOUTUBE_URL_VARIABLE)
        {
            Ok(Some(_)) => crate::conversation::providers::STAND_IN_SECRET,
            _ => api_key,
        };
        youtube::YouTubeClient::new(self.http.clone(), &self.youtube_base_url, api_key)
    }

    /// Handle a media message of a device. `false` means it is not one.
    /// `with_screen` is whether the device has a screen: YouTube is only
    /// searched and played for a device that has.
    pub async fn handle(
        &self,
        actor: &Actor,
        with_screen: bool,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        match envelope.kind.as_str() {
            "media.sources.list"
            | "media.source.connect"
            | "media.source.test"
            | "media.source.remove" => self.handle_admin(actor, envelope).await,
            "media.find"
            | "media.play"
            | "media.browse.sources"
            | "media.browse.artists"
            | "media.browse.albums"
            | "media.browse.album_tracks" => self.handle_device(actor, with_screen, envelope).await,
            _ => Ok(false),
        }
    }

    /// The client of a stored source, signed in with its secret from the vault.
    fn client_for(&self, record: &MediaSourceRecord) -> Result<SourceClient, PortError> {
        let summary = &record.summary;
        let secret = self
            .vault
            .get(&secret_name(&summary.source_id, summary.source_kind))
            .ok_or_else(|| PortError::other("the source's secret is not in the vault"))?;
        let base_url = || {
            summary
                .base_url
                .clone()
                .ok_or_else(|| PortError::other("the source has no server address"))
        };
        let http = self.http.clone();
        Ok(match summary.source_kind {
            MediaSourceKind::OpenSubsonic => {
                SourceClient::OpenSubsonic(opensubsonic::OpenSubsonicClient::new(
                    http,
                    &base_url()?,
                    summary.account_name.clone().unwrap_or_default(),
                    secret,
                ))
            }
            MediaSourceKind::Jellyfin => SourceClient::Jellyfin(jellyfin::JellyfinClient::new(
                http,
                &base_url()?,
                secret,
                record.remote_user_id.clone().unwrap_or_default(),
            )),
            MediaSourceKind::YouTube => SourceClient::YouTube(self.youtube_client(&secret)),
        })
    }

    /// Send a reply to the device that asked.
    fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }

    /// Read the body of a message. A body that does not fit is logged and the
    /// message is dropped: `None`.
    fn decode<M: Message>(&self, envelope: &Envelope) -> Option<M> {
        match envelope.decode::<M>()? {
            Ok(message) => Some(message),
            Err(error) => {
                tracing::warn!("bad {}: {error}", envelope.kind);
                None
            }
        }
    }

    /// Refuse a message for a reason other than rights.
    fn refuse(&self, actor: &Actor, re: MessageId, refusal: Refusal) {
        self.reply(
            actor,
            re,
            &AdminRefused {
                reason: refusal.reason,
                detail: refusal.detail,
            },
        );
    }

    /// Refuse a message for lack of rights.
    fn deny(&self, actor: &Actor, re: MessageId, reason: &str) {
        self.reply(
            actor,
            re,
            &PermissionDenied {
                reason: reason.to_string(),
            },
        );
    }
}

/// Why a media message was refused. It goes out as `admin.refused`.
struct Refusal {
    reason: AdminRefusedReason,
    detail: Option<String>,
}

impl Refusal {
    fn invalid(detail: &str) -> Self {
        Self {
            reason: AdminRefusedReason::InvalidValue,
            detail: Some(detail.to_owned()),
        }
    }

    fn not_found() -> Self {
        Self {
            reason: AdminRefusedReason::NotFound,
            detail: None,
        }
    }
}

impl From<PortError> for Refusal {
    fn from(error: PortError) -> Self {
        let reason = match error.kind {
            PortErrorKind::NotFound => AdminRefusedReason::NotFound,
            PortErrorKind::Refused => AdminRefusedReason::InvalidValue,
            PortErrorKind::Unavailable
            | PortErrorKind::TimedOut
            | PortErrorKind::Older
            | PortErrorKind::Other => AdminRefusedReason::ServiceFailed,
        };
        Self {
            reason,
            detail: Some(error.message),
        }
    }
}

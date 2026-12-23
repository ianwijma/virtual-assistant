//! The admin's messages about media sources. Admins only. No reply carries a
//! password, a token or a key.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::media::{
    MediaSourceConnect, MediaSourceConnected, MediaSourceKind, MediaSourceRemove,
    MediaSourceRemoved, MediaSourceSummary, MediaSourceTest, MediaSourceTested, MediaSourcesList,
    MediaSourcesListed,
};
use reqwest::Url;

use super::jellyfin::JellyfinClient;
use super::opensubsonic::OpenSubsonicClient;
use super::source::SourceClient;
use super::youtube::YouTubeClient;
use super::{MediaService, MediaSourceRecord, Refusal, secret_name};
use crate::admin::permit::admin_only;
use crate::identity::secrets::new_id;

/// Whether `address` is an http or https address with a host and nothing a
/// login could hide in: no user info, no query and no fragment.
fn is_plain_http_address(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
    })
}

/// What connecting a source came to.
enum Connection {
    Connected(MediaSourceSummary),
    /// The source did not accept the connection test. Nothing was stored.
    Failed(String),
}

impl MediaService {
    pub(super) async fn handle_admin(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(actor, envelope.id, "only an admin may manage media sources");
            return Ok(true);
        }
        let re = envelope.id;
        match envelope.kind.as_str() {
            "media.sources.list" => {
                if self.decode::<MediaSourcesList>(envelope).is_some() {
                    match self.summaries(|_| true) {
                        Ok(sources) => self.reply(actor, re, &MediaSourcesListed { sources }),
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            "media.source.connect" => {
                if let Some(message) = self.decode::<MediaSourceConnect>(envelope) {
                    match self.connect(actor, message).await {
                        Ok(Connection::Connected(source)) => {
                            self.reply(actor, re, &MediaSourceConnected { source });
                        }
                        Ok(Connection::Failed(detail)) => self.reply(
                            actor,
                            re,
                            &MediaSourceTested {
                                source_id: None,
                                works: false,
                                detail: Some(detail),
                            },
                        ),
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            "media.source.test" => {
                if let Some(message) = self.decode::<MediaSourceTest>(envelope) {
                    match self.test(&message.source_id).await {
                        Ok(reply) => self.reply(actor, re, &reply),
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            "media.source.remove" => {
                if let Some(message) = self.decode::<MediaSourceRemove>(envelope) {
                    match self.remove(&message.source_id).await {
                        Ok(()) => self.reply(
                            actor,
                            re,
                            &MediaSourceRemoved {
                                source_id: message.source_id,
                            },
                        ),
                        Err(refusal) => self.refuse(actor, re, refusal),
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The sources that `keep` lets through, as a device sees them.
    pub(super) fn summaries(
        &self,
        keep: impl Fn(MediaSourceKind) -> bool,
    ) -> Result<Vec<MediaSourceSummary>, Refusal> {
        Ok(self
            .store
            .list()?
            .into_iter()
            .map(|record| record.summary)
            .filter(|summary| keep(summary.source_kind))
            .collect())
    }

    /// Test the connection, and only then store the source and its secret.
    async fn connect(
        &self,
        actor: &Actor,
        message: MediaSourceConnect,
    ) -> Result<Connection, Refusal> {
        let blank = |text: &str| text.trim().is_empty();
        let kind = message.source_kind;
        if blank(&message.display_name) || blank(&message.secret) {
            return Err(Refusal::invalid("a name and a password or key are needed"));
        }
        let (base_url, account_name) = if kind == MediaSourceKind::YouTube {
            if self
                .store
                .list()?
                .iter()
                .any(|record| record.summary.source_kind == kind)
            {
                return Err(Refusal::invalid("YouTube is already connected"));
            }
            (None, None)
        } else {
            let base_url = message
                .base_url
                .as_deref()
                .map(str::trim)
                .map(|url| url.trim_end_matches('/'))
                .filter(|url| is_plain_http_address(url))
                .ok_or_else(|| {
                    Refusal::invalid(
                        "the server address must be an http or https address without a login, query or fragment",
                    )
                })?;
            let account_name = message
                .account_name
                .as_deref()
                .filter(|name| !blank(name))
                .ok_or_else(|| Refusal::invalid("a user name is needed"))?;
            (Some(base_url.to_owned()), Some(account_name.to_owned()))
        };

        let http = self.http.clone();
        let (client, secret, remote_user_id) = match (kind, &base_url, &account_name) {
            (MediaSourceKind::OpenSubsonic, Some(base_url), Some(account_name)) => (
                SourceClient::OpenSubsonic(OpenSubsonicClient::new(
                    http,
                    base_url,
                    account_name,
                    &message.secret,
                )),
                message.secret.clone(),
                None,
            ),
            (MediaSourceKind::Jellyfin, Some(base_url), Some(account_name)) => {
                // The password is used once. Only the access token is kept.
                let signed_in =
                    JellyfinClient::authenticate(&http, base_url, account_name, &message.secret)
                        .await;
                match signed_in {
                    Ok((access_token, user_id)) => (
                        SourceClient::Jellyfin(JellyfinClient::new(
                            http,
                            base_url,
                            &access_token,
                            &user_id,
                        )),
                        access_token,
                        Some(user_id),
                    ),
                    Err(error) => return Ok(Connection::Failed(error.message)),
                }
            }
            _ => (
                SourceClient::YouTube(YouTubeClient::new(
                    http,
                    &self.youtube_base_url,
                    &message.secret,
                )),
                message.secret.clone(),
                None,
            ),
        };
        if let Err(error) = client.ping().await {
            return Ok(Connection::Failed(error.message));
        }

        let summary = MediaSourceSummary {
            source_id: new_id(),
            source_kind: kind,
            display_name: message.display_name.trim().to_owned(),
            base_url,
            account_name,
        };
        let record = MediaSourceRecord {
            summary: summary.clone(),
            remote_user_id,
            connected_by_person_id: actor.person.as_ref().map(|person| person.0.clone()),
            connected_at: jiff::Timestamp::now().as_millisecond(),
        };
        // The row first, then the secret. When the secret cannot be kept, the
        // row goes again. What can be left is a row an admin sees and removes,
        // never a secret nobody knows about. The lock keeps a remove from coming
        // between the two.
        let _storing = self.storing.lock().await;
        self.store.insert(&record)?;
        let name = secret_name(&summary.source_id, kind);
        if let Err(error) = self.vault.set(&name, &secret) {
            let _ = self.store.remove(&summary.source_id);
            return Err(PortError::other(error.to_string()).into());
        }
        Ok(Connection::Connected(summary))
    }

    async fn test(&self, source_id: &str) -> Result<MediaSourceTested, Refusal> {
        let record = self.store.get(source_id)?.ok_or_else(Refusal::not_found)?;
        let outcome = self.client_for(&record)?.ping().await;
        Ok(MediaSourceTested {
            source_id: Some(source_id.to_owned()),
            works: outcome.is_ok(),
            detail: outcome.err().map(|error| error.message),
        })
    }

    async fn remove(&self, source_id: &str) -> Result<(), Refusal> {
        let _storing = self.storing.lock().await;
        let record = self.store.get(source_id)?.ok_or_else(Refusal::not_found)?;
        // The secret first. When that fails the row stays, and a retry works. A
        // secret that is already gone counts as done.
        let summary = record.summary;
        self.vault
            .remove(&secret_name(&summary.source_id, summary.source_kind))
            .map_err(|error| PortError::other(error.to_string()))?;
        if !self.store.remove(source_id)? {
            return Err(Refusal::not_found());
        }
        Ok(())
    }
}

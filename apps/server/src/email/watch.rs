//! Watching the mailboxes: look for new emails, notify, and forget old ones.
//!
//! The inbox is polled, not held open. The first look at a mailbox only notes
//! how far the inbox goes, so the emails that were already there do not each
//! make a notification.

use std::fmt::{Debug, Display};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_imap::Client;
use futures::TryStreamExt;
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::email::{EmailNotificationLevel, ImapSecurity, MailboxOwner, MailboxSettings};
use heem_protocol::ids::{PersonId, Timestamp};
use mail_parser::MessageParser;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;

use super::masked::Masked;
use super::store::{Cursor, NewEmail, UnnotifiedEmail};
use super::{EmailService, app_password_name, is_plain_port};
use crate::identity::secrets::new_id;

/// What a failed look says. Fixed words: nothing the mail server wrote.
const COULD_NOT_CONNECT: &str = "could not connect to the mail server";
const LOGIN_REFUSED: &str = "the mail server refused the login";
const SERVER_ERROR: &str = "the mail server gave an error";

/// The source of the notifications of new emails, for the notification rules.
const EMAIL_SOURCE: &str = "email";

/// How long one look at one mailbox may take, connecting included.
const IMAP_TIMEOUT: Duration = Duration::from_secs(30);

/// What one look at an inbox found.
struct Inbox {
    uid_validity: Option<u32>,
    /// The highest email number in the inbox, or the one last seen when the
    /// inbox has nothing newer.
    highest_uid: u32,
    /// The new emails: their number and their whole text.
    new_emails: Vec<(u32, Vec<u8>)>,
}

/// An email as the watch keeps it.
struct ParsedEmail {
    from_address: String,
    from_display: String,
    reply_address: String,
    to_addresses: String,
    subject: String,
    message_id_header: Option<String>,
    sent_at: Option<Timestamp>,
    body_text: String,
    attachment_count: u32,
}

impl EmailService {
    /// Look at a mailbox once. Returns how many new emails were noticed. The
    /// first look, and a look at an inbox whose numbers started again, notify
    /// nothing.
    pub async fn check_mailbox(&self, mailbox_id: &str) -> Result<usize, PortError> {
        let mailbox = self
            .store
            .mailbox(mailbox_id)?
            .ok_or_else(|| PortError::new(PortErrorKind::NotFound, "no such mailbox"))?;
        let password = self
            .vault
            .get(&app_password_name(mailbox_id))
            .ok_or_else(|| PortError::new(PortErrorKind::Refused, "the mailbox has no password"))?;
        let cursor = self.store.cursor(mailbox_id)?.unwrap_or(Cursor {
            last_seen_uid: None,
            uid_validity: None,
        });
        let inbox = timeout(IMAP_TIMEOUT, read_inbox(&mailbox, &password, cursor))
            .await
            .map_err(|_| unavailable("the mail server took too long"))??;

        let fresh = cursor.last_seen_uid.is_none() || cursor.uid_validity != inbox.uid_validity;
        let mut last_seen_uid = inbox.highest_uid;
        if !fresh {
            for (uid, raw) in inbox.new_emails {
                match self.keep_email(&mailbox, uid, inbox.uid_validity.unwrap_or(0), &raw) {
                    Ok(()) => {}
                    Err(error) => {
                        // Stop here: the next look starts again at this email.
                        tracing::warn!("cannot keep a new email: {error:?}");
                        last_seen_uid = uid.saturating_sub(1).max(cursor.last_seen_uid.unwrap());
                        break;
                    }
                }
            }
        }
        self.store.set_cursor(
            mailbox_id,
            Cursor {
                last_seen_uid: Some(last_seen_uid),
                uid_validity: inbox.uid_validity,
            },
        )?;
        // After the emails are kept, so a restart in between loses no
        // notification: an email with none is posted on the next look.
        self.notify_unnotified(&mailbox).await
    }

    /// Delete the emails older than their mailbox keeps them. Returns how many.
    pub fn remove_expired(&self) -> Result<usize, PortError> {
        self.store.remove_expired(self.clock.now())
    }

    /// Look at every mailbox, and forget old emails, every `every`. Errors are
    /// logged. Never returns.
    pub async fn run_watch(self: Arc<Self>, every: Duration) {
        loop {
            match self.store.mailboxes() {
                Ok(mailboxes) => {
                    for mailbox in mailboxes {
                        if let Err(error) = self.check_mailbox(&mailbox.mailbox_id).await {
                            tracing::warn!(
                                "cannot check mailbox {}: {error:?}",
                                mailbox.mailbox_id
                            );
                        }
                    }
                }
                Err(error) => tracing::warn!("cannot list the mailboxes: {error:?}"),
            }
            if let Err(error) = self.remove_expired() {
                tracing::warn!("cannot remove old emails: {error:?}");
            }
            tokio::time::sleep(every).await;
        }
    }

    /// Keep one email. An email that cannot be read, or was kept before, is
    /// passed over.
    fn keep_email(
        &self,
        mailbox: &MailboxSettings,
        uid: u32,
        uid_validity: u32,
        raw: &[u8],
    ) -> Result<(), PortError> {
        let Some(parsed) = parse_email(raw) else {
            tracing::warn!("cannot read email {uid} of mailbox {}", mailbox.mailbox_id);
            return Ok(());
        };
        self.store.insert_email(&NewEmail {
            email_id: new_id(),
            mailbox_id: mailbox.mailbox_id.clone(),
            imap_uid: uid,
            uid_validity,
            message_id_header: parsed.message_id_header,
            from_address: parsed.from_address,
            from_display: parsed.from_display,
            reply_address: parsed.reply_address,
            to_addresses: parsed.to_addresses,
            subject: parsed.subject,
            sent_at: parsed.sent_at,
            body_text: parsed.body_text,
            attachment_count: parsed.attachment_count,
            received_at: self.clock.now(),
        })?;
        Ok(())
    }

    /// Post the notification of every email of a mailbox that has none. Returns
    /// how many were posted.
    async fn notify_unnotified(&self, mailbox: &MailboxSettings) -> Result<usize, PortError> {
        let pending = self.store.unnotified_emails(&mailbox.mailbox_id)?;
        let mut posted = 0;
        for email in pending {
            let (title, body) = self.notification_text(mailbox, &email).await;
            let notification_id = match &mailbox.owner {
                MailboxOwner::Person { person_id } => self.notifications.post_to_person_from(
                    person_id.clone(),
                    EMAIL_SOURCE,
                    &title,
                    &body,
                ),
                MailboxOwner::Household => {
                    self.notifications
                        .post_to_household(EMAIL_SOURCE, &title, &body)
                }
            };
            self.store
                .set_email_notification(&email.email_id, &notification_id.0)?;
            posted += 1;
        }
        Ok(posted)
    }

    /// The title and the text of the notification, by the mailbox's level.
    async fn notification_text(
        &self,
        mailbox: &MailboxSettings,
        email: &UnnotifiedEmail,
    ) -> (String, String) {
        match mailbox.notification_level {
            EmailNotificationLevel::Least => {
                let name = match &mailbox.owner {
                    MailboxOwner::Person { person_id } => self.person_name(person_id),
                    MailboxOwner::Household => None,
                };
                let body = match name {
                    Some(name) => format!("{name}, you have a new email"),
                    None => "You have a new email".to_owned(),
                };
                ("New email".to_owned(), body)
            }
            EmailNotificationLevel::Title => (email.from_display.clone(), email.subject.clone()),
            EmailNotificationLevel::Summary => {
                let text = format!("{}\n{}", email.subject, email.body_text);
                let summary = self
                    .ai
                    .summarise(&text)
                    .await
                    .map(|summary| summary.trim().to_owned())
                    .filter(|summary| !summary.is_empty());
                (
                    email.from_display.clone(),
                    summary.unwrap_or_else(|| email.subject.clone()),
                )
            }
        }
    }

    fn person_name(&self, person: &PersonId) -> Option<String> {
        self.store.person_name(person).ok().flatten()
    }
}

/// Connect to a mailbox, read what is new in its inbox and sign out.
async fn read_inbox(
    mailbox: &MailboxSettings,
    password: &str,
    cursor: Cursor,
) -> Result<Inbox, PortError> {
    // The IMAP client only ever sees the placeholder: see `Masked`.
    let placeholder = format!("heem-password-{}", new_id());
    let address = (mailbox.imap_host.as_str(), mailbox.imap_port);
    let tcp = TcpStream::connect(address)
        .await
        .map_err(|_| unavailable(COULD_NOT_CONNECT))?;
    if is_plain_port(mailbox.imap_port) {
        let stream = Masked::new(tcp, &placeholder, password);
        return read_inbox_over(
            Client::new(stream),
            &mailbox.login_name,
            &placeholder,
            cursor,
        )
        .await;
    }
    let ImapSecurity::Tls = mailbox.imap_security;
    let name = ServerName::try_from(mailbox.imap_host.clone())
        .map_err(|_| unavailable(COULD_NOT_CONNECT))?;
    let tls = TlsConnector::from(tls_config())
        .connect(name, tcp)
        .await
        .map_err(|_| unavailable(COULD_NOT_CONNECT))?;
    let stream = Masked::new(tls, &placeholder, password);
    read_inbox_over(
        Client::new(stream),
        &mailbox.login_name,
        &placeholder,
        cursor,
    )
    .await
}

async fn read_inbox_over<T>(
    mut client: Client<T>,
    login_name: &str,
    password: &str,
    cursor: Cursor,
) -> Result<Inbox, PortError>
where
    T: AsyncRead + AsyncWrite + Unpin + Debug + Send,
{
    // The server's greeting. The errors of the mail server are not passed on:
    // their text comes from outside, and may echo what was sent.
    client
        .read_response()
        .await
        .map_err(|_| unavailable(COULD_NOT_CONNECT))?;
    let mut session = client
        .login(login_name, password)
        .await
        .map_err(|_| unavailable(LOGIN_REFUSED))?;
    let selected = session
        .select("INBOX")
        .await
        .map_err(|_| unavailable(SERVER_ERROR))?;
    let uid_validity = selected.uid_validity;
    let fresh = cursor.last_seen_uid.is_none() || cursor.uid_validity != uid_validity;

    let mut new_emails = Vec::new();
    let highest_uid = if fresh {
        selected
            .uid_next
            .ok_or_else(|| unavailable(SERVER_ERROR))?
            .saturating_sub(1)
    } else {
        let last = cursor.last_seen_uid.unwrap_or(0);
        let fetches: Vec<_> = session
            .uid_fetch(format!("{}:*", last + 1), "(UID BODY.PEEK[])")
            .await
            .map_err(|_| unavailable(SERVER_ERROR))?
            .try_collect()
            .await
            .map_err(|_| unavailable(SERVER_ERROR))?;
        // `n:*` also answers with the last email when it is lower than `n`.
        for fetch in &fetches {
            if let (Some(uid), Some(body)) = (fetch.uid, fetch.body())
                && uid > last
            {
                new_emails.push((uid, body.to_vec()));
            }
        }
        new_emails.sort_by_key(|(uid, _)| *uid);
        new_emails.last().map_or(last, |(uid, _)| *uid)
    };
    // Signing out is politeness: the look is done either way.
    let _ = session.logout().await;
    Ok(Inbox {
        uid_validity,
        highest_uid,
        new_emails,
    })
}

fn parse_email(raw: &[u8]) -> Option<ParsedEmail> {
    let message = MessageParser::new().parse(raw)?;
    let sender = message.from().and_then(|from| from.first());
    let from_address = sender
        .as_ref()
        .and_then(|sender| sender.address())
        .unwrap_or_default()
        .to_owned();
    let from_display = sender
        .as_ref()
        .and_then(|sender| sender.name())
        .filter(|name| !name.is_empty())
        .map_or_else(|| from_address.clone(), str::to_owned);
    let to_addresses = message
        .to()
        .into_iter()
        .flat_map(|to| to.mailboxes())
        .filter_map(|recipient| recipient.address().map(str::to_owned))
        .collect::<Vec<_>>()
        .join(", ");
    let reply_address = message
        .reply_to()
        .and_then(|reply_to| reply_to.first())
        .and_then(|reply_to| reply_to.address())
        .filter(|address| !address.is_empty())
        .map_or_else(|| from_address.clone(), str::to_owned);
    Some(ParsedEmail {
        from_address,
        from_display,
        reply_address,
        to_addresses,
        subject: message.subject().unwrap_or_default().to_owned(),
        message_id_header: message.message_id().map(str::to_owned),
        sent_at: message
            .date()
            .map(|date| Timestamp(date.to_timestamp() * 1000)),
        body_text: message
            .body_text(0)
            .map(|text| text.into_owned())
            .unwrap_or_default(),
        attachment_count: message.attachments().len() as u32,
    })
}

/// The TLS settings for mail servers: the roots of the machine.
fn tls_config() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut roots = rustls::RootCertStore::empty();
            let found = rustls_native_certs::load_native_certs();
            for error in &found.errors {
                tracing::warn!("cannot load a root certificate: {error}");
            }
            roots.add_parsable_certificates(found.certs);
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("the ring provider has the default protocol versions")
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(config)
        })
        .clone()
}

fn unavailable(error: impl Display) -> PortError {
    PortError::new(PortErrorKind::Unavailable, error.to_string())
}

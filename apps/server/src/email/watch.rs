//! Watching the mailboxes: look for new emails, notify, and forget old ones.
//!
//! The inbox is polled, not held open. The first look at a mailbox only notes
//! how far the inbox goes, so the emails that were already there do not each
//! make a notification.

use std::fmt::{Debug, Display};
use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_imap::imap_proto::BodyStructure;
use async_imap::{Client, Session};
use futures::stream::FuturesUnordered;
use futures::{StreamExt, TryStreamExt};
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::email::{EmailNotificationLevel, ImapSecurity, MailboxOwner, MailboxSettings};
use heem_protocol::ids::{PersonId, Timestamp};
use heem_protocol::notifications::{NotificationId, NotificationOwner};
use mail_parser::MessageParser;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;

use super::login_code::shows_code;
use super::masked::Masked;
use super::store::{Cursor, EmailStore, NewEmail, UnnotifiedEmail};
use super::{CodeCheck, EmailService, app_password_name, is_plain_port};
use crate::identity::secrets::new_id;

/// What a failed look says. Fixed words: nothing the mail server wrote.
const COULD_NOT_CONNECT: &str = "could not connect to the mail server";
const LOGIN_REFUSED: &str = "the mail server refused the login";
const SERVER_ERROR: &str = "the mail server gave an error";

/// The source of the notifications of new emails, for the notification rules.
const EMAIL_SOURCE: &str = "email";

/// How long one step with the mail server may take: connecting, signing in,
/// selecting the inbox, a search, and each fetch of one email. A look is the
/// sum of its steps, so one slow email cannot hold the others back.
const IMAP_STEP_TIMEOUT: Duration = Duration::from_secs(20);

/// How long signing out may take. It runs apart from the look: its result is not needed.
const LOGOUT_TIMEOUT: Duration = Duration::from_secs(5);

/// The most new emails one look fetches. A backlog is read over several looks.
const CATCH_UP_BATCH: usize = 25;

/// How many bytes of the text of an email are fetched. An attachment is never
/// downloaded whole.
const TEXT_LIMIT: usize = 262_144;

/// The text of an email whose text could not be fetched.
const UNREADABLE_TEXT: &str = "The text of this email could not be read.";

/// How many looks may fail to fetch the text of a new email before it is kept
/// without it, so one email never holds back the ones after it for long.
const TEXT_FETCH_TRIES: u32 = 3;

/// How the fetch of the text of an email went.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TextFetch {
    Complete,
    /// The mail server answered without the text: trying again will not help.
    Missing,
    /// A time limit or an error: a later try may work.
    Failed,
}

/// What one look at an inbox found.
struct Inbox {
    uid_validity: Option<u32>,
    /// The highest email number dealt with: kept, or gone from the inbox. When
    /// the inbox has nothing newer, the one last seen.
    highest_uid: u32,
}

/// One email as fetched: the header, and the first part of the text.
struct Fetched {
    uid: u32,
    raw: Vec<u8>,
    /// The number of attachments, from the structure the mail server gave.
    attachment_count: Option<u32>,
    /// How the fetch of the text went. Unless complete, only the header is there.
    text: TextFetch,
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
    /// Look at a mailbox once. Returns how many notifications were posted. The
    /// first look, and a look at an inbox whose numbers started again, notify
    /// nothing. The notifications that are still to post are posted whatever
    /// the mail server did: an outage does not hold them back.
    pub async fn check_mailbox(&self, mailbox_id: &str) -> Result<usize, PortError> {
        let looked = self.look_at_mailbox(mailbox_id).await;
        let posted = self.notify_unnotified(mailbox_id).await;
        looked?;
        posted
    }

    /// Keep the new emails of a mailbox and move its place in the inbox. All
    /// of it works from one snapshot of the mailbox: when the mailbox is
    /// replaced meanwhile, nothing is stored.
    async fn look_at_mailbox(&self, mailbox_id: &str) -> Result<(), PortError> {
        let stored = self
            .store
            .mailbox(mailbox_id)?
            .ok_or_else(|| PortError::new(PortErrorKind::NotFound, "no such mailbox"))?;
        let (mailbox, generation, cursor) = (stored.settings, stored.generation, stored.cursor);
        let password = self
            .vault
            .get(&app_password_name(mailbox_id, generation))
            .ok_or_else(|| PortError::new(PortErrorKind::Refused, "the mailbox has no password"))?;
        let replaced = || PortError::new(PortErrorKind::Refused, "the mailbox was replaced");
        // Each email is kept, and the place in the inbox moved past it, as soon
        // as it is fetched: a later email that times out loses none before it.
        // An email whose text failed for a while is not kept, and the place
        // stays before it, until it failed `TEXT_FETCH_TRIES` looks.
        let mut keep = |fetched: Fetched, uid_validity: Option<u32>| -> Result<bool, PortError> {
            let uid = fetched.uid;
            if fetched.text == TextFetch::Failed {
                let tries = self
                    .store
                    .add_text_fetch_failure(mailbox_id, generation, uid_validity.unwrap_or(0), uid)?
                    .ok_or_else(replaced)?;
                if tries < TEXT_FETCH_TRIES {
                    return Ok(false);
                }
            }
            self.keep_email(&mailbox, generation, uid_validity.unwrap_or(0), fetched)?;
            let moved = self.store.set_cursor(
                mailbox_id,
                generation,
                Cursor {
                    last_seen_uid: Some(uid),
                    uid_validity,
                },
            )?;
            if moved { Ok(true) } else { Err(replaced()) }
        };
        let inbox = read_inbox(&mailbox, &password, cursor, &mut keep).await?;

        let moved = self.store.set_cursor(
            mailbox_id,
            generation,
            Cursor {
                last_seen_uid: Some(inbox.highest_uid),
                uid_validity: inbox.uid_validity,
            },
        )?;
        if !moved {
            tracing::info!("mailbox {mailbox_id} was replaced during a look: nothing stored");
        }
        Ok(())
    }

    /// Delete the emails older than their mailbox keeps them, and their
    /// notifications with them. Returns how many.
    pub fn remove_expired(&self) -> Result<usize, PortError> {
        let notifications = self.store.remove_expired(self.clock.now())?;
        self.remove_notifications()?;
        Ok(notifications.len())
    }

    /// Delete, on every device, the notifications of emails that were deleted
    /// and are still noted to remove: also those a restart or an error left.
    pub(super) fn remove_notifications(&self) -> Result<(), PortError> {
        for id in self.store.pending_notification_removals()? {
            // Noted as done only once the removal is stored with the
            // notifications: a failed save leaves it noted for the next pass.
            self.notifications
                .remove_notification(&NotificationId(id.clone()))?;
            self.store.notification_removed(&id)?;
        }
        Ok(())
    }

    /// Look at every mailbox, and forget old emails, every `every`. Errors are
    /// logged. Never returns.
    pub async fn run_watch(self: Arc<Self>, every: Duration) {
        loop {
            match self.store.mailboxes() {
                Ok(mailboxes) => {
                    for stored in mailboxes {
                        let mailbox_id = stored.settings.mailbox_id;
                        // Also posts the notifications that are still to post,
                        // whatever the mail server answered.
                        if let Err(error) = self.check_mailbox(&mailbox_id).await {
                            tracing::warn!("cannot check mailbox {mailbox_id}: {error:?}");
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
        generation: i64,
        uid_validity: u32,
        fetched: Fetched,
    ) -> Result<(), PortError> {
        let email = email_to_keep(
            &mailbox.mailbox_id,
            uid_validity,
            fetched,
            Some(new_id()),
            self.clock.now(),
        );
        if let Some(email) = email {
            self.store.insert_email(&email, generation)?;
        }
        Ok(())
    }

    /// Post the notification of every email of a mailbox that is not saved as
    /// posted yet. Returns how many were posted. An email carries its
    /// notification id from the start, and posting an id twice changes
    /// nothing, so a retry after a failure is safe.
    async fn notify_unnotified(&self, mailbox_id: &str) -> Result<usize, PortError> {
        let Some(stored) = self.store.mailbox(mailbox_id)? else {
            return Ok(0);
        };
        let (mailbox, generation) = (stored.settings, stored.generation);
        let pending = self.store.unnotified_emails(mailbox_id)?;
        // Taken before this look posts, so a check that fails now waits for a later look.
        let to_recheck = self.store.emails_to_recheck(mailbox_id)?;
        let owner = match &mailbox.owner {
            MailboxOwner::Person { person_id } => NotificationOwner::Person {
                person: person_id.clone(),
            },
            MailboxOwner::Household => NotificationOwner::Household,
        };
        // The texts and the code checks of all the emails are made at the same
        // time, and each notification goes out as soon as its own are done, so
        // a slow model holds no email back behind another.
        let mailbox = &mailbox;
        let mut prepared: FuturesUnordered<_> = pending
            .into_iter()
            .map(|email| async move {
                let ((title, text), check) = tokio::join!(
                    self.notification_text(mailbox, &email),
                    self.code_for_row(mailbox, &email)
                );
                let body = match text {
                    // Checked last, on the very text that is shown.
                    NotificationText::Summary(summary) if shows_code(&summary, &check) => {
                        SUMMARY_WITH_CODE.to_owned()
                    }
                    NotificationText::Summary(body) | NotificationText::Plain(body) => body,
                };
                (email, title, body, check)
            })
            .collect();
        let mut posted = 0;
        while let Some((email, title, body, check)) = prepared.next().await {
            // The mailbox may have been replaced while the text was made. A
            // replacement waits until the notification is handed over.
            let lock = self.mailbox_lock(mailbox_id);
            let _publishing = lock.read().await;
            if !self.store.generation_is_current(mailbox_id, generation)? {
                return Ok(posted);
            }
            self.notifications.post_email(
                NotificationId(email.notification_id.clone()),
                owner.clone(),
                EMAIL_SOURCE,
                &title,
                &body,
                check.code().is_some(),
                |transaction| {
                    EmailStore::set_email_notified(transaction, &email.email_id, self.clock.now())
                },
            )?;
            if check == CodeCheck::Unknown {
                self.store.code_check_failed(&email.email_id)?;
            }
            posted += 1;
        }
        drop(prepared);
        self.recheck_codes(to_recheck).await?;
        Ok(posted)
    }

    /// Check again the emails whose check for a login code did not finish
    /// when their notification went out, at an earlier look. A code found adds
    /// Copy code to the notification, without a second alert. After
    /// `CODE_CHECK_TRIES` checks that did not finish, the email is left
    /// without it.
    async fn recheck_codes(&self, emails: Vec<UnnotifiedEmail>) -> Result<(), PortError> {
        let checks = emails.iter().map(|email| async move {
            (email, self.code_in(&email.subject, &email.body_text).await)
        });
        for (email, check) in futures::future::join_all(checks).await {
            match check {
                CodeCheck::Found(_) => {
                    self.notifications
                        .mark_login_code(&NotificationId(email.notification_id.clone()))?;
                    self.store.code_check_done(&email.email_id)?;
                }
                CodeCheck::NoCode => self.store.code_check_done(&email.email_id)?,
                CodeCheck::Unknown => {
                    if self.store.code_check_failed(&email.email_id)? >= CODE_CHECK_TRIES {
                        self.store.code_check_done(&email.email_id)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The title and the text of the notification, by the mailbox's level. A
    /// household mailbox always gets the least: its notification can reach a
    /// device that is shared. The email itself is opened from the notification
    /// on a person's own device.
    async fn notification_text(
        &self,
        mailbox: &MailboxSettings,
        email: &UnnotifiedEmail,
    ) -> (String, NotificationText) {
        let level = match mailbox.owner {
            MailboxOwner::Person { .. } => mailbox.notification_level,
            MailboxOwner::Household => EmailNotificationLevel::Least,
        };
        match level {
            EmailNotificationLevel::Least => {
                let name = match &mailbox.owner {
                    MailboxOwner::Person { person_id } => self.person_name(person_id),
                    MailboxOwner::Household => None,
                };
                let body = match name {
                    Some(name) => format!("{name}, you have a new email"),
                    None => "You have a new email".to_owned(),
                };
                ("New email".to_owned(), NotificationText::Plain(body))
            }
            EmailNotificationLevel::Title => (
                email.from_display.clone(),
                NotificationText::Plain(email.subject.clone()),
            ),
            EmailNotificationLevel::Summary => {
                let text = format!("{}\n{}", email.subject, email.body_text);
                let summary = self
                    .ai
                    .summarise(&text)
                    .await
                    .map(|summary| summary.trim().to_owned())
                    .filter(|summary| !summary.is_empty());
                // Without a summary the subject stands in, checked like one.
                (
                    email.from_display.clone(),
                    NotificationText::Summary(summary.unwrap_or_else(|| email.subject.clone())),
                )
            }
        }
    }

    /// The login code, when the notification offers Copy code: the email holds
    /// one, and the row shows buttons at all. A household mailbox's row says
    /// only "New email", and so does the least level: neither has buttons. The
    /// code is only held to keep it out of the summary; it is never stored.
    async fn code_for_row(&self, mailbox: &MailboxSettings, email: &UnnotifiedEmail) -> CodeCheck {
        let with_buttons = matches!(mailbox.owner, MailboxOwner::Person { .. })
            && mailbox.notification_level != EmailNotificationLevel::Least;
        if !with_buttons {
            return CodeCheck::NoCode;
        }
        self.code_in(&email.subject, &email.body_text).await
    }

    fn person_name(&self, person: &PersonId) -> Option<String> {
        self.store.person_name(person).ok().flatten()
    }
}

/// The text of a notification: the summary level's text (the AI's summary, or
/// the subject in its place), which is checked for a code, or the text of a
/// lower level, shown as it is.
enum NotificationText {
    Summary(String),
    Plain(String),
}

/// The text in place of a summary that holds a login code: the code is
/// copied with the button, never shown in the notification.
const SUMMARY_WITH_CODE: &str = "An email with a login code";

/// How many checks for a login code may not finish before an email is left
/// without Copy code: the first, when the notification goes out, and the
/// later looks'.
const CODE_CHECK_TRIES: u32 = 3;

/// Run one step with the mail server within its time limit.
async fn within<F: Future>(step: F) -> Result<F::Output, PortError> {
    timeout(IMAP_STEP_TIMEOUT, step)
        .await
        .map_err(|_| unavailable("the mail server took too long"))
}

/// The connection to a mail server, plain (the fake servers of the tests) or
/// encrypted, behind one type.
pub(super) trait ImapStream: AsyncRead + AsyncWrite + Unpin + Debug + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Debug + Send> ImapStream for T {}

/// A signed-in session with a mailbox's server.
pub(super) type ImapSession = Session<Box<dyn ImapStream>>;

/// Connect to a mailbox's server and sign in. The errors of the mail server
/// are not passed on: their text comes from outside, and may echo what was sent.
pub(super) async fn sign_in(
    mailbox: &MailboxSettings,
    password: &str,
) -> Result<ImapSession, PortError> {
    // The IMAP client only ever sees the placeholder: see `Masked`.
    let placeholder = format!("heem-password-{}", new_id());
    let address = (mailbox.imap_host.as_str(), mailbox.imap_port);
    let tcp = within(TcpStream::connect(address))
        .await?
        .map_err(|_| unavailable(COULD_NOT_CONNECT))?;
    let stream: Box<dyn ImapStream> = if is_plain_port(mailbox.imap_port) {
        Box::new(Masked::new(tcp, &placeholder, password))
    } else {
        let ImapSecurity::Tls = mailbox.imap_security;
        let name = ServerName::try_from(mailbox.imap_host.clone())
            .map_err(|_| unavailable(COULD_NOT_CONNECT))?;
        let tls = within(TlsConnector::from(tls_config()).connect(name, tcp))
            .await?
            .map_err(|_| unavailable(COULD_NOT_CONNECT))?;
        Box::new(Masked::new(tls, &placeholder, password))
    };
    let mut client = Client::new(stream);
    // The server's greeting.
    within(client.read_response())
        .await?
        .map_err(|_| unavailable(COULD_NOT_CONNECT))?;
    within(client.login(&mailbox.login_name, &placeholder))
        .await?
        .map_err(|_| unavailable(LOGIN_REFUSED))
}

/// Sign out apart from the work: its result is not needed, so a server that
/// does not answer cannot hold the work up.
pub(super) fn sign_out(mut session: ImapSession) {
    tokio::spawn(async move {
        let _ = timeout(LOGOUT_TIMEOUT, session.logout()).await;
    });
}

/// Connect to a mailbox, read what is new in its inbox and sign out. Each new
/// email is given to `keep` as soon as it is fetched.
async fn read_inbox<K>(
    mailbox: &MailboxSettings,
    password: &str,
    cursor: Cursor,
    keep: &mut K,
) -> Result<Inbox, PortError>
where
    K: FnMut(Fetched, Option<u32>) -> Result<bool, PortError> + Send,
{
    let mut session = sign_in(mailbox, password).await?;
    let selected = within(session.select("INBOX"))
        .await?
        .map_err(|_| unavailable(SERVER_ERROR))?;
    let uid_validity = selected.uid_validity;
    let fresh = cursor.last_seen_uid.is_none() || cursor.uid_validity != uid_validity;

    let highest_possible = selected
        .uid_next
        .ok_or_else(|| unavailable(SERVER_ERROR))?
        .saturating_sub(1);
    let highest_uid = if fresh {
        highest_possible
    } else {
        let last = cursor.last_seen_uid.unwrap_or(0);
        let mut keep = |fetched| keep(fetched, uid_validity);
        catch_up(&mut session, last, highest_possible, &mut keep).await?
    };
    // Signing out is politeness: it runs apart, so a server that does not
    // answer cannot take the emails of this look with it.
    sign_out(session);
    Ok(Inbox {
        uid_validity,
        highest_uid,
    })
}

/// Fetch one email: its header, and the first part of its text, one fetch each
/// with a time limit of its own. `Ok(None)` when the inbox does not have it.
/// A text that cannot be fetched gives the email with its header only. A text
/// that failed (a time limit or an error) also gives `false` for "go on": the
/// connection is not trusted after it.
async fn fetch_email<T>(
    session: &mut Session<T>,
    uid: u32,
) -> Result<Option<(Fetched, bool)>, PortError>
where
    T: AsyncRead + AsyncWrite + Unpin + Debug + Send,
{
    let header = within(async {
        session
            .uid_fetch(
                uid.to_string(),
                "(UID RFC822.SIZE BODYSTRUCTURE BODY.PEEK[HEADER])",
            )
            .await?
            .try_collect::<Vec<_>>()
            .await
    })
    .await?
    .map_err(|_| unavailable(SERVER_ERROR))?;
    let Some(found) = header.iter().find(|fetch| fetch.uid == Some(uid)) else {
        return Ok(None);
    };
    let Some(head) = found.header() else {
        return Err(unavailable(SERVER_ERROR));
    };
    let mut raw = head.to_vec();
    let attachment_count = found.bodystructure().map(count_attachments);

    // Only the first part of the text: an attachment is never downloaded whole.
    let text = within(async {
        session
            .uid_fetch(
                uid.to_string(),
                format!("(UID BODY.PEEK[TEXT]<0.{TEXT_LIMIT}>)"),
            )
            .await?
            .try_collect::<Vec<_>>()
            .await
    })
    .await
    .and_then(|fetched| fetched.map_err(|_| unavailable(SERVER_ERROR)));
    // No answer for the email (a time limit, an error, or a `NO`, which the
    // IMAP client gives as an empty answer) may pass; an answer without the
    // text will not.
    let text = match text
        .ok()
        .and_then(|fetched| fetched.into_iter().find(|fetch| fetch.uid == Some(uid)))
    {
        None => TextFetch::Failed,
        Some(fetch) => match fetch.text() {
            Some(text) => {
                raw.extend_from_slice(text);
                TextFetch::Complete
            }
            None => TextFetch::Missing,
        },
    };
    Ok(Some((
        Fetched {
            uid,
            raw,
            attachment_count,
            text,
        },
        text != TextFetch::Failed,
    )))
}

/// How many parts of the structure of an email are attachments.
fn count_attachments(structure: &BodyStructure<'_>) -> u32 {
    let attached = |common: &async_imap::imap_proto::BodyContentCommon<'_>| {
        common
            .disposition
            .as_ref()
            .is_some_and(|disposition| disposition.ty.eq_ignore_ascii_case("attachment"))
    };
    match structure {
        BodyStructure::Multipart { bodies, .. } => bodies.iter().map(count_attachments).sum(),
        BodyStructure::Text { common, .. } => u32::from(attached(common)),
        BodyStructure::Basic { common, .. } | BodyStructure::Message { common, .. } => {
            u32::from(attached(common) || !common.ty.ty.eq_ignore_ascii_case("text"))
        }
    }
}

/// The new emails above `last`, up to `upper` (the highest number the inbox
/// has given out), at most one batch, each fetched on its own and given to
/// `keep` at once. Returns the highest number that is dealt with: kept, or
/// gone from the inbox. The numbers are dealt with in order, so the place in
/// the inbox never jumps over an email that is still there. A fetch that fails,
/// or an email `keep` does not keep yet, ends the look: the next one starts at
/// that email.
async fn catch_up<T, K>(
    session: &mut Session<T>,
    last: u32,
    upper: u32,
    keep: &mut K,
) -> Result<u32, PortError>
where
    T: AsyncRead + AsyncWrite + Unpin + Debug + Send,
    K: FnMut(Fetched) -> Result<bool, PortError> + Send,
{
    if last >= upper {
        return Ok(last);
    }
    // Ask which numbers exist, with a real upper bound, and fetch only a batch.
    let mut asked: Vec<u32> = within(session.uid_search(format!("UID {}:{upper}", last + 1)))
        .await?
        .map_err(|_| unavailable(SERVER_ERROR))?
        .into_iter()
        .filter(|uid| *uid > last && *uid <= upper)
        .collect();
    asked.sort_unstable();
    let whole = asked.len() <= CATCH_UP_BATCH;
    asked.truncate(CATCH_UP_BATCH);
    let Some(&highest_asked) = asked.last() else {
        // Nothing is there: every number up to `upper` was removed.
        return Ok(upper);
    };

    let mut dealt_with = last;
    for uid in asked {
        match fetch_email(session, uid).await {
            Ok(Some((fetched, go_on))) => {
                match keep(fetched) {
                    Ok(true) => {}
                    Ok(false) => {
                        // Its text failed: the next look tries it again.
                        return Ok(dealt_with);
                    }
                    Err(error) => {
                        // Stop here: the next look starts again at this email.
                        tracing::warn!("cannot keep a new email: {error:?}");
                        return Ok(dealt_with);
                    }
                }
                dealt_with = uid;
                if !go_on {
                    // Kept with its header only. The connection is dropped:
                    // the next look goes on after it.
                    return Ok(dealt_with);
                }
            }
            Ok(None) => {
                // Asked and not returned: gone since, or the answer was cut
                // short. Only a number the inbox no longer has is passed over.
                let still_there = within(session.uid_search(format!("UID {uid}")))
                    .await
                    .and_then(|found| found.map_err(|_| unavailable(SERVER_ERROR)))
                    .map(|found| !found.is_empty())
                    .unwrap_or(true);
                if still_there {
                    return Ok(dealt_with);
                }
                dealt_with = uid;
            }
            Err(error) => {
                // The header did not arrive: stop before this email.
                tracing::warn!("cannot fetch email {uid}: {error:?}");
                return Ok(dealt_with);
            }
        }
    }
    if whole && dealt_with == highest_asked {
        // Every number above it, up to `upper`, was removed.
        dealt_with = upper;
    }
    Ok(dealt_with)
}

/// An email as it is kept, from what was fetched: the one way both the watch
/// and a search make it, so the Reply-To, the addresses, the subject and the
/// attachment count come out the same. `None` when the email cannot be read.
fn email_to_keep(
    mailbox_id: &str,
    uid_validity: u32,
    fetched: Fetched,
    notification_id: Option<String>,
    received_at: Timestamp,
) -> Option<NewEmail> {
    let uid = fetched.uid;
    let Some(mut parsed) = parse_email(&fetched.raw) else {
        tracing::warn!("cannot read email {uid} of mailbox {mailbox_id}");
        return None;
    };
    if let Some(count) = fetched.attachment_count {
        parsed.attachment_count = count;
    }
    let body_text_complete = fetched.text == TextFetch::Complete;
    if !body_text_complete {
        parsed.body_text = UNREADABLE_TEXT.to_owned();
    }
    Some(NewEmail {
        email_id: new_id(),
        notification_id,
        mailbox_id: mailbox_id.to_owned(),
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
        body_text_complete,
        attachment_count: parsed.attachment_count,
        received_at,
    })
}

/// What a search at the mail provider sends: each line but the last ends with
/// a literal's length, and the next line starts with the literal. One line
/// alone is a search in plain ASCII, with quoted strings only.
pub(super) struct ImapCriteria {
    pub lines: Vec<String>,
    /// Whether the criteria hold UTF-8, sent as literals.
    pub utf8: bool,
}

/// Search the inbox of a mailbox and fetch the `most` newest emails found, as
/// they are kept, with no notification. The criteria were made safe by the
/// caller. Like the watch, it reads with `BODY.PEEK`, so no read flag
/// changes; and it moves nothing in the table. A server that refuses a search
/// in UTF-8 gives nothing found. An email whose text failed for a while is
/// left out, so it is not kept without its text.
pub(super) async fn search_inbox(
    mailbox: &MailboxSettings,
    password: &str,
    criteria: &ImapCriteria,
    most: usize,
    found_at: Timestamp,
) -> Result<Vec<NewEmail>, PortError> {
    let mut session = sign_in(mailbox, password).await?;
    let selected = within(session.select("INBOX"))
        .await?
        .map_err(|_| unavailable(SERVER_ERROR))?;
    let uid_validity = selected.uid_validity.unwrap_or(0);
    let uids = if criteria.utf8 {
        search_in_utf8(&mut session, &criteria.lines).await?
    } else {
        within(session.uid_search(criteria.lines.concat()))
            .await?
            .map_err(|_| unavailable(SERVER_ERROR))?
            .into_iter()
            .collect()
    };
    let mut uids = uids;
    // The newest first.
    uids.sort_unstable_by(|a, b| b.cmp(a));
    uids.truncate(most);
    let mut found = Vec::new();
    for uid in uids {
        let Ok(Some((fetched, go_on))) = fetch_email(&mut session, uid).await else {
            break;
        };
        if fetched.text == TextFetch::Failed {
            break;
        }
        found.extend(email_to_keep(
            &mailbox.mailbox_id,
            uid_validity,
            fetched,
            None,
            found_at,
        ));
        if !go_on {
            break;
        }
    }
    sign_out(session);
    Ok(found)
}

/// A search with UTF-8 strings: `CHARSET UTF-8` with the strings as literals.
/// When the server refuses that and accepts UTF-8 (`UTF8=ACCEPT`), it is
/// enabled and the search sent again without the charset. A server that
/// refuses both gives nothing found.
async fn search_in_utf8(
    session: &mut ImapSession,
    lines: &[String],
) -> Result<Vec<u32>, PortError> {
    if let Some(found) = search_with_literals(session, "CHARSET UTF-8 ", lines).await? {
        return Ok(found);
    }
    let capabilities = within(session.capabilities())
        .await?
        .map_err(|_| unavailable(SERVER_ERROR))?;
    if !capabilities.has_str("UTF8=ACCEPT") {
        return Ok(Vec::new());
    }
    let enabled = within(session.run_command_and_check_ok("ENABLE UTF8=ACCEPT")).await?;
    if enabled.is_err() {
        return Ok(Vec::new());
    }
    Ok(search_with_literals(session, "", lines)
        .await?
        .unwrap_or_default())
}

/// Send `UID SEARCH` with literals, line by line, waiting for the server's go
/// ahead before each literal. `None` when the server refused the search.
async fn search_with_literals(
    session: &mut ImapSession,
    prefix: &str,
    lines: &[String],
) -> Result<Option<Vec<u32>>, PortError> {
    use async_imap::imap_proto::{MailboxDatum, Response, Status};

    let Some((first, rest)) = lines.split_first() else {
        return Ok(Some(Vec::new()));
    };
    let tag = within(session.run_command(format!("UID SEARCH {prefix}{first}")))
        .await?
        .map_err(|_| unavailable(SERVER_ERROR))?;
    let mut rest = rest.iter();
    let mut found = Vec::new();
    loop {
        let response = within(session.read_response())
            .await?
            .map_err(|_| unavailable(SERVER_ERROR))?
            .ok_or_else(|| unavailable(SERVER_ERROR))?;
        match response.parsed() {
            Response::Continue { .. } => {
                let Some(line) = rest.next() else {
                    return Err(unavailable(SERVER_ERROR));
                };
                within(session.run_command_untagged(line))
                    .await?
                    .map_err(|_| unavailable(SERVER_ERROR))?;
            }
            Response::MailboxData(MailboxDatum::Search(uids)) => found.extend(uids),
            Response::Done {
                tag: done, status, ..
            } if done.0 == tag.0 => {
                return Ok((*status == Status::Ok).then_some(found));
            }
            _ => {}
        }
    }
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

//! Email: the mailboxes the server watches, and the login code of a new email.
//!
//! The admin sets up a mailbox for a person. The app password is only ever sent
//! to the server: no reply carries it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{AssistantId, PersonId};
use crate::notifications::NotificationId;

/// How much of a new email its notification shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EmailNotificationLevel {
    /// "<Name>, you have a new email".
    Least,
    /// Who it is from and the subject.
    Title,
    /// A summary of the text, made by the AI.
    Summary,
}

/// How the server connects to the mailbox to read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ImapSecurity {
    /// Encrypted from the start. The only way to read a mailbox: the password is
    /// never sent in the clear.
    Tls,
}

/// How the server connects to send a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SmtpSecurity {
    /// Encrypted from the start.
    Tls,
    /// Starts plain, then switches to encrypted.
    Starttls,
}

/// Whose a mailbox is.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum MailboxOwner {
    /// One person's. Only that person reads and replies to its emails.
    Person {
        /// The person.
        person_id: PersonId,
    },
    /// The household's. Any signed-in person of the household reads and replies
    /// to its emails, and its notifications go to the household.
    Household,
}

/// A watched mailbox as the admin panel shows it. It has no password.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MailboxSettings {
    /// The mailbox's opaque id, made by the server.
    pub mailbox_id: String,
    /// Whose the mailbox is.
    pub owner: MailboxOwner,
    /// The mailbox's email address.
    pub email_address: String,
    /// The server that is read.
    pub imap_host: String,
    /// The port of the server that is read.
    pub imap_port: u16,
    /// How the server that is read is reached.
    pub imap_security: ImapSecurity,
    /// The server that sends replies.
    pub smtp_host: String,
    /// The port of the server that sends replies.
    pub smtp_port: u16,
    /// How the server that sends replies is reached.
    pub smtp_security: SmtpSecurity,
    /// The name to sign in with.
    pub login_name: String,
    /// How much of a new email its notification shows.
    pub notification_level: EmailNotificationLevel,
    /// How many days an email is kept.
    pub kept_for_days: u32,
    /// Whether an app password is stored for the mailbox.
    pub has_app_password: bool,
}

/// Admin to server: list the watched mailboxes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct EmailMailboxesList {}

impl Message for EmailMailboxesList {
    const TYPE: &'static str = "email.mailboxes.list";
}

/// Server to admin: the watched mailboxes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailMailboxes {
    /// The mailboxes.
    pub mailboxes: Vec<MailboxSettings>,
}

impl Message for EmailMailboxes {
    const TYPE: &'static str = "email.mailboxes";
}

/// Admin to server: add a mailbox or change one. The reply is the full list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailMailboxSet {
    /// The mailbox to change. None: a new mailbox.
    pub mailbox_id: Option<String>,
    /// Whose the mailbox is.
    pub owner: MailboxOwner,
    /// The mailbox's email address.
    pub email_address: String,
    /// The server that is read.
    pub imap_host: String,
    /// The port of the server that is read.
    pub imap_port: u16,
    /// How the server that is read is reached.
    pub imap_security: ImapSecurity,
    /// The server that sends replies.
    pub smtp_host: String,
    /// The port of the server that sends replies.
    pub smtp_port: u16,
    /// How the server that sends replies is reached.
    pub smtp_security: SmtpSecurity,
    /// The name to sign in with.
    pub login_name: String,
    /// How much of a new email its notification shows.
    pub notification_level: EmailNotificationLevel,
    /// How many days an email is kept. None: keep the current number, or 7 for
    /// a new mailbox.
    pub kept_for_days: Option<u32>,
    /// The app password. None: keep the stored one. Needed for a new mailbox.
    pub app_password: Option<String>,
}

impl Message for EmailMailboxSet {
    const TYPE: &'static str = "email.mailbox.set";
}

/// Admin to server: do these servers take this login name and app password? Nothing is
/// stored and no mail is read or sent. Answered with [`EmailSignInTried`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailSignInTry {
    /// The server that is read.
    pub imap_host: String,
    /// The port of the server that is read.
    pub imap_port: u16,
    /// How the server that is read is reached.
    pub imap_security: ImapSecurity,
    /// The server that sends replies.
    pub smtp_host: String,
    /// The port of the server that sends replies.
    pub smtp_port: u16,
    /// How the server that sends replies is reached.
    pub smtp_security: SmtpSecurity,
    /// The name to sign in with.
    pub login_name: String,
    /// The app password.
    pub app_password: String,
}

impl Message for EmailSignInTry {
    const TYPE: &'static str = "email.sign_in.try";
}

/// How trying a login name and an app password went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EmailSignInOutcome {
    /// Both servers take them.
    Works,
    /// A server does not take them.
    Refused,
    /// A server cannot be reached, or does not answer in time.
    Unreachable,
}

/// Server to admin: how it went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailSignInTried {
    /// How it went.
    pub outcome: EmailSignInOutcome,
}

impl Message for EmailSignInTried {
    const TYPE: &'static str = "email.sign_in.tried";
}

/// Admin to server: stop watching a mailbox and forget its password and emails.
/// The reply is the full list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailMailboxRemove {
    /// The mailbox to remove.
    pub mailbox_id: String,
}

impl Message for EmailMailboxRemove {
    const TYPE: &'static str = "email.mailbox.remove";
}

/// Which email a device means: by the notification posted for it, or by its
/// own id. Its debug form leaves the ids out, so they are never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EmailReference {
    /// The email a notification is about.
    Notification {
        /// The notification of the new email.
        notification_id: NotificationId,
    },
    /// The email with this id.
    Email {
        /// The email's opaque id.
        email_id: String,
    },
}

impl std::fmt::Debug for EmailReference {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Notification { .. } => "EmailReference::Notification",
            Self::Email { .. } => "EmailReference::Email",
        })
    }
}

/// Device to server: the login code of an email.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailLoginCodeGet {
    /// The email.
    pub email: EmailReference,
}

impl Message for EmailLoginCodeGet {
    const TYPE: &'static str = "email.login_code.get";
}

/// Server to device: the login code, or none when the email has none or is not
/// the person's. Its debug form leaves the code out, so it is never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailLoginCode {
    /// The email that was asked for.
    pub email: EmailReference,
    /// The login code in the email.
    pub login_code: Option<String>,
}

impl std::fmt::Debug for EmailLoginCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EmailLoginCode")
            .field("email", &self.email)
            .field("has_login_code", &self.login_code.is_some())
            .finish()
    }
}

impl Message for EmailLoginCode {
    const TYPE: &'static str = "email.login_code";
}

/// Device to server: an email.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailGet {
    /// The email.
    pub email: EmailReference,
}

impl Message for EmailGet {
    const TYPE: &'static str = "email.get";
}

/// An email, as a device shows it and starts a reply to it. Its debug form
/// leaves out its text and ids, so they are never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailDetails {
    /// The email's opaque id. A reply names it.
    pub email_id: String,
    /// The sender's name, or their address when they gave none.
    pub from_display: String,
    /// Who sent it.
    pub from_address: String,
    /// Where a reply goes: its Reply-To, else its From.
    pub reply_address: String,
    /// The subject a reply gets.
    pub reply_subject: String,
    /// The address of the mailbox it came to: a reply is sent from it.
    pub mailbox_address: String,
    /// The addresses it was sent to, joined with commas.
    pub to_addresses: String,
    /// The subject.
    pub subject: String,
    /// When it was sent, in milliseconds since 1970. None when it has no date.
    pub sent_at: Option<i64>,
    /// The plain text.
    pub text: String,
    /// How many attachments it has. They are not kept.
    pub attachment_count: u32,
    /// Its Message-ID header, without angle brackets. None when it has none.
    pub message_id_header: Option<String>,
    /// Whether a login code was found in it. The code is asked with
    /// `email.login_code.get`.
    pub has_login_code: bool,
}

impl std::fmt::Debug for EmailDetails {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EmailDetails")
            .field("sent_at", &self.sent_at)
            .field("attachment_count", &self.attachment_count)
            .field("has_login_code", &self.has_login_code)
            .finish_non_exhaustive()
    }
}

/// Server to device: the email, or none when it is gone or not the person's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailEmail {
    /// The email that was asked for.
    pub email_reference: EmailReference,
    /// The email.
    pub email: Option<EmailDetails>,
}

impl Message for EmailEmail {
    const TYPE: &'static str = "email.email";
}

/// Device to server: send a person's own words as a reply to the email of a
/// notification. The person has seen the address, the subject and the text, and
/// said yes to them. Answered by [`EmailReplyResult`]. Its debug form leaves out
/// the text and the address, so they are never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailReplySend {
    /// The notification of the email.
    pub notification_id: NotificationId,
    /// The page's own key for this press of Send. The result carries it back, also over
    /// a later connection, so it is never taken for that of another text.
    pub attempt_key: String,
    /// The address that was shown. The reply goes nowhere else.
    pub reply_address: String,
    /// The person's words.
    pub reply_text: String,
}

impl std::fmt::Debug for EmailReplySend {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EmailReplySend")
            .finish_non_exhaustive()
    }
}

impl Message for EmailReplySend {
    const TYPE: &'static str = "email.reply_send";
}

/// What came of a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EmailReplyOutcome {
    /// The mail server took it. The notification is answered.
    Sent,
    /// Not sent: there was no connection to the server. Said by the core, which
    /// does not keep it for later.
    NoConnection,
    /// Not sent: the email or its notification is gone, or is not for this
    /// person on this device.
    Gone,
    /// Not sent: the email's reply address is not the one that was shown.
    OtherAddress,
    /// Not sent: a reply to this notification went out before.
    AlreadyReplied,
    /// Not sent: another reply to this notification is on its way. It can still fail.
    OnItsWay,
    /// Not sent: the address holds characters that are not seen or turn the text
    /// around, so it can look like another address.
    MisleadingAddress,
    /// Not sent: there are no words in it.
    Empty,
    /// Not sent: the mail server could not be reached, or refused it.
    MailServerFailed,
    /// Not sent: the mail server refused the sign-in, or the mailbox has no app
    /// password. Trying again does not help.
    SignInRefused,
    /// The mail server stopped answering while it was handed over: it may or may
    /// not have gone out.
    Unknown,
}

/// Server to device, or core to page: what came of `email.reply_send`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailReplyResult {
    /// The notification that was replied to.
    pub notification_id: NotificationId,
    /// The key of the press of Send it is about.
    pub attempt_key: String,
    /// What came of it.
    pub outcome: EmailReplyOutcome,
}

impl Message for EmailReplyResult {
    const TYPE: &'static str = "email.reply_result";
}

/// Device to server: have an assistant summarise an email. The answer is a
/// normal turn with no line for the person. An email that is gone, or not the
/// person's, gets `email.email` without one, and no turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailSummarise {
    /// The assistant that is asked.
    pub assistant: AssistantId,
    /// The email.
    pub email: EmailReference,
}

impl Message for EmailSummarise {
    const TYPE: &'static str = "email.summarise";
}

/// What a person's words about an email are for: the button they pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EmailWordsPurpose {
    /// Reply: the words are what to say in reply to the email.
    Reply,
    /// Ask a question: the words ask about the email.
    Question,
}

/// The email a person's words are about, and what the words are for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AboutEmail {
    /// The email.
    pub email: EmailReference,
    /// The button that was pressed.
    pub purpose: EmailWordsPurpose,
}

/// Server to device: too many turns wait, so the Summarise press or the words
/// about this email were not taken.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailTurnBusy {
    /// The email that was named.
    pub email_reference: EmailReference,
}

impl Message for EmailTurnBusy {
    const TYPE: &'static str = "email.turn_busy";
}

/// Server to device: the turn of a Summarise press starts now, so the press no
/// longer waits. It answers `email.summarise`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EmailSummaryStarted {
    /// The email that was named.
    pub email_reference: EmailReference,
}

impl Message for EmailSummaryStarted {
    const TYPE: &'static str = "email.summary_started";
}

/// The household's model for background work: the summaries of new emails,
/// and the login codes the simple pattern does not find. It is here while email
/// is its only user.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackgroundModel {
    /// The AI provider, as an assistant names it: `openrouter` or `ollama`.
    pub provider_name: String,
    /// The model of that provider.
    pub model_name: String,
}

/// Admin to server: the household's model for background work.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct BackgroundModelGet {}

impl Message for BackgroundModelGet {
    const TYPE: &'static str = "background_model.get";
}

/// Admin to server: set the household's model for background work. The reply
/// is `background_model`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackgroundModelSet {
    /// The model to use.
    pub model: BackgroundModel,
}

impl Message for BackgroundModelSet {
    const TYPE: &'static str = "background_model.set";
}

/// Admin to server: use no model for background work, so no email text goes to
/// an AI. The reply is `background_model`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct BackgroundModelClear {}

impl Message for BackgroundModelClear {
    const TYPE: &'static str = "background_model.clear";
}

/// Server to admin: the household's model for background work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackgroundModelState {
    /// The model. None: none is set, and no email text goes to an AI.
    pub model: Option<BackgroundModel>,
}

impl Message for BackgroundModelState {
    const TYPE: &'static str = "background_model";
}

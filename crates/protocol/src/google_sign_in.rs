//! Signing in with Google: a short code that a person types on Google's own page.
//!
//! Google sends nobody back to a server at home, so the device shows a code, the person
//! types it on Google's page on any phone or computer, and the device asks the server from
//! time to time whether that is done. An accepted sign-in goes on as after an emailed code,
//! with `signin.accepted` and `signin.register`.
//!
//! The household registers its own app at Google. Its secret is only ever sent to the
//! server: no reply carries it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::Timestamp;

/// Device to server: which ways to sign in are there besides an emailed code? Answered to
/// anyone, before a sign-in too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct SignInMethodsRead {}

impl Message for SignInMethodsRead {
    const TYPE: &'static str = "signin.methods_read";
}

/// Server to device: the ways to sign in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SignInMethods {
    /// Google is set up.
    pub has_google: bool,
}

impl Message for SignInMethods {
    const TYPE: &'static str = "signin.methods";
}

/// Device to server: start a sign-in with Google. Answered with [`GoogleCode`] or
/// [`GoogleRefused`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct GoogleSignInStart {}

impl Message for GoogleSignInStart {
    const TYPE: &'static str = "signin.google_start";
}

/// Server to device: what the person types on Google's page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleCode {
    /// A secret of this device: it asks with it how the attempt stands, also on a later
    /// connection. Never shown.
    pub attempt_token: String,
    /// The code to type.
    pub user_code: String,
    /// The address of Google's page.
    pub verification_url: String,
    /// How long the code works from now on, in milliseconds. Not a time, as the clock of
    /// the device can be wrong.
    pub valid_for_ms: u32,
}

impl Message for GoogleCode {
    const TYPE: &'static str = "signin.google_code";
}

/// Device to server: is the person done on Google's page? Answered with [`GoogleWaiting`],
/// `signin.accepted` or [`GoogleRefused`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleSignInCheck {
    /// The token of the [`GoogleCode`].
    pub attempt_token: String,
}

impl Message for GoogleSignInCheck {
    const TYPE: &'static str = "signin.google_check";
}

/// Device to server: the person went back or left. The attempt signs nobody in any more.
/// There is no answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleSignInCancel {
    /// The token of the [`GoogleCode`].
    pub attempt_token: String,
}

impl Message for GoogleSignInCancel {
    const TYPE: &'static str = "signin.google_cancel";
}

/// Server to device: not yet. Ask again in some seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct GoogleWaiting {}

impl Message for GoogleWaiting {
    const TYPE: &'static str = "signin.google_waiting";
}

/// Why a sign-in with Google, or linking an account, did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GoogleRefusedReason {
    /// No admin has set Google up.
    NotSetUp,
    /// The person said no on Google's page.
    Denied,
    /// The code is too old, or the server does not know the attempt.
    Expired,
    /// The Google account belongs to nobody here.
    UnknownAccount,
    /// Somebody else here has this account.
    AccountTaken,
    /// Too many codes were asked for.
    TooManyTries,
    /// Google cannot be reached, or does not accept the household's app.
    Unavailable,
}

/// Server to device: it did not work.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleRefused {
    /// Why.
    pub reason: GoogleRefusedReason,
}

impl Message for GoogleRefused {
    const TYPE: &'static str = "signin.google_refused";
}

/// A Google account that signs a person in, besides the one with their own address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GoogleAccount {
    /// Google's own id of the account, which never changes.
    pub google_account_id: String,
    /// Its email address when it was linked.
    pub account_email: String,
    /// When it was linked.
    pub linked_at: Timestamp,
}

/// Person to server: read their own linked accounts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct GoogleAccountsRead {}

impl Message for GoogleAccountsRead {
    const TYPE: &'static str = "google_accounts.read";
}

/// Server to person: their own linked accounts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleAccounts {
    /// Google is set up. When it is not, nothing can be linked.
    pub is_set_up: bool,
    /// The accounts, the first linked first.
    pub accounts: Vec<GoogleAccount>,
}

impl Message for GoogleAccounts {
    const TYPE: &'static str = "google_accounts.list";
}

/// Person to server: start linking an account. Answered with [`GoogleCode`] or
/// [`GoogleRefused`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct GoogleAccountLink {}

impl Message for GoogleAccountLink {
    const TYPE: &'static str = "google_accounts.link";
}

/// Person to server: is the linking done? Answered with [`GoogleWaiting`],
/// [`GoogleAccounts`] or [`GoogleRefused`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleAccountLinkCheck {
    /// The token of the [`GoogleCode`].
    pub attempt_token: String,
}

impl Message for GoogleAccountLinkCheck {
    const TYPE: &'static str = "google_accounts.link_check";
}

/// Person to server: they went back or left the page. The attempt links nothing any more.
/// There is no answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleAccountLinkCancel {
    /// The token of the [`GoogleCode`].
    pub attempt_token: String,
}

impl Message for GoogleAccountLinkCancel {
    const TYPE: &'static str = "google_accounts.link_cancel";
}

/// Person to server: this account does not sign them in any more. Answered with
/// [`GoogleAccounts`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleAccountUnlink {
    /// The account.
    pub google_account_id: String,
}

impl Message for GoogleAccountUnlink {
    const TYPE: &'static str = "google_accounts.unlink";
}

/// Admin to server: read how Google is set up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct GoogleSettingsRead {}

impl Message for GoogleSettingsRead {
    const TYPE: &'static str = "google_sign_in.settings_read";
}

/// Admin to server: set Google up with the household's own app at Google.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleSettingsWrite {
    /// The id of the app. None: nobody signs in with Google, and the secret goes too.
    pub client_id: Option<String>,
    /// A new secret of the app. Absent: the stored one stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub client_secret: Option<String>,
}

impl Message for GoogleSettingsWrite {
    const TYPE: &'static str = "google_sign_in.settings_write";
}

/// Server to admin: how Google is set up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleSettings {
    /// The id of the app.
    pub client_id: Option<String>,
    /// Whether a secret is stored. The secret itself is never sent.
    pub has_client_secret: bool,
}

impl Message for GoogleSettings {
    const TYPE: &'static str = "google_sign_in.settings";
}

/// Admin to server: ask Google whether it accepts the app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct GoogleSettingsTest {}

impl Message for GoogleSettingsTest {
    const TYPE: &'static str = "google_sign_in.test";
}

/// Server to admin: how the test went.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct GoogleSettingsTested {
    /// Google accepts the app.
    pub works: bool,
    /// What Google said, in one sentence.
    pub detail: String,
}

impl Message for GoogleSettingsTested {
    const TYPE: &'static str = "google_sign_in.tested";
}

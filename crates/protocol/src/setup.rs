//! The first-run set-up of a new server.
//!
//! The first admin is the first person who confirms an emailed code with
//! the ordinary `signin.*` messages while the server has no admin.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// How the connection to the mail server is encrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MailSecurity {
    /// TLS from the start.
    Tls,
    /// The connection starts plain and switches to TLS.
    StartTls,
    /// No encryption. An admin switches encryption off on purpose.
    None,
}

/// Server to device: the server has no admin yet, so set-up is open.
///
/// Sent after `session.welcome` on a connection without a credential. The web app gets
/// it until the first set-up is finished, only as that fact: with no suggested address,
/// and with `mail_account_set` false whatever the server has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetupNeeded {
    /// Whether the mail account is already saved.
    pub mail_account_set: bool,
    /// What the set-up's address field is filled with: the household's address
    /// when one was chosen, else the server's first number address on the home
    /// network. Absent when it has neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub suggested_household_address: Option<String>,
}

impl Message for SetupNeeded {
    const TYPE: &'static str = "setup.needed";
}

/// Device to server: the mail account the server sends its codes from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetupMailAccount {
    /// The host name of the mail server.
    pub host: String,
    /// The port of the mail server.
    pub port: u16,
    /// How the connection is encrypted.
    pub security: MailSecurity,
    /// The user name for the mail server.
    pub username: String,
    /// The password for the mail server.
    pub password: String,
    /// The address the mails are sent from.
    pub from_address: String,
}

impl Message for SetupMailAccount {
    const TYPE: &'static str = "setup.mail_account";
}

/// Device to server: the name of the household and the language chosen on the
/// welcome.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetupHousehold {
    /// The name of the household.
    pub household_name: String,
    /// The language of the welcome, a BCP 47 tag such as `en`. The server keeps
    /// it as the household's interface language, and keeps English in place of a
    /// language the interface does not have.
    pub interface_language: String,
    /// The household's time zone, an IANA name such as `Europe/Amsterdam`. The
    /// server refuses a name it does not know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub time_zone: Option<String>,
    /// The household's one address, a host only: a number address or a domain
    /// name, without a scheme, port or path. It is fixed once the default
    /// household assistant exists.
    pub household_address: String,
    /// The admin was told that the household's address does not lead to this
    /// server, and goes on with it.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub household_address_confirmed: bool,
}

impl Message for SetupHousehold {
    const TYPE: &'static str = "setup.household";
}

/// Device to server: the AI provider of the default household assistant.
///
/// The save makes that assistant: it serves guests, has every module and is
/// on every device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetupAiProvider {
    /// The name of the assistant.
    pub assistant_name: String,
    /// The language it speaks, for example `en`.
    pub language: String,
    /// The AI provider, for example `openrouter`.
    pub provider_name: String,
    /// The model at that provider. Empty until the provider's default is set.
    pub model_name: String,
    /// The provider's API key. The server keeps it in the vault.
    pub api_key: String,
    /// The household's address as the sender saw it. This step fixes the
    /// stored one, so it is refused when the two differ.
    pub household_address: String,
}

impl Message for SetupAiProvider {
    const TYPE: &'static str = "setup.ai_provider";
}

/// Server to device: the mail account, the household name or the AI provider was saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct SetupSaved {}

impl Message for SetupSaved {
    const TYPE: &'static str = "setup.saved";
}

/// Why a set-up message was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SetupRefusedReason {
    /// The server has an admin. Only an admin may change this now.
    AlreadySetUp,
    /// The mail account could not send a mail.
    MailFailed,
    /// The first admin has not confirmed their email on this connection yet.
    AdminNotSignedIn,
    /// The server cannot run this AI or speech provider.
    ProviderNotSupported,
    /// The provider needs an API key, and neither the message nor the vault has one.
    ApiKeyMissing,
    /// The vault could not be written.
    VaultFailed,
    /// The assistant's name has no letter or digit, so it cannot be called by it.
    AssistantNameNotValid,
    /// The server does not know the household's time zone by this name.
    TimeZoneNotKnown,
    /// The household's address is no number address or domain name that
    /// devices could reach the server at.
    HouseholdAddressNotValid,
    /// The household's address is fixed: the set-up is past it.
    HouseholdAddressFixed,
    /// The household's address does not lead to this server. Nothing is saved;
    /// sent again with `household_address_confirmed` it is.
    HouseholdAddressElsewhere,
    /// No household address is chosen yet: the AI provider step, which fixes
    /// it, is refused.
    HouseholdAddressMissing,
    /// The household's address is not the one the sender of the AI provider
    /// step saw. `setup.needed` with the stored one is sent before this.
    HouseholdAddressChanged,
}

/// Server to device: a set-up message was refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SetupRefused {
    /// Why it was refused.
    pub reason: SetupRefusedReason,
    /// The mail server's answer, when the mail account failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
}

impl Message for SetupRefused {
    const TYPE: &'static str = "setup.refused";
}

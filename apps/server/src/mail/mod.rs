//! Outgoing mail: the account the server sends sign-in codes from.

use std::fmt;

use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use serde::{Deserialize, Serialize};

use crate::calendar::mail_date_now;
use crate::vault::{Vault, VaultError};

/// The name the mail account is stored under in the vault.
pub const VAULT_SECRET_NAME: &str = "mail_account";

/// How the connection to the mail server is secured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MailSecurity {
    /// TLS from the first byte (usually port 465).
    Tls,
    /// A plain connection upgraded with STARTTLS (usually port 587).
    StartTls,
    /// No encryption. Only for a mail server on the same machine or in tests.
    None,
}

/// The mail account the server sends mail from.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAccount {
    /// The mail server's host name.
    pub host: String,
    /// The mail server's port.
    pub port: u16,
    /// How the connection is secured.
    pub security: MailSecurity,
    /// The sign-in name. Empty when the server needs none.
    pub username: String,
    /// The sign-in password.
    pub password: String,
    /// The address the mail is sent from.
    pub from_address: String,
}

impl fmt::Debug for MailAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MailAccount")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("security", &self.security)
            .field("username", &self.username)
            .field("password", &"<hidden>")
            .field("from_address", &self.from_address)
            .finish()
    }
}

impl MailAccount {
    /// Keep the account in the vault, as one secret.
    pub fn save(&self, vault: &Vault) -> Result<(), VaultError> {
        let text = serde_json::to_string(self).map_err(|e| VaultError::Format(e.to_string()))?;
        vault.set(VAULT_SECRET_NAME, &text)
    }

    /// The account kept in the vault. `None` when none was saved yet.
    pub fn load(vault: &Vault) -> Result<Option<Self>, VaultError> {
        vault
            .get(VAULT_SECRET_NAME)
            .map(|text| serde_json::from_str(&text).map_err(|e| VaultError::Format(e.to_string())))
            .transpose()
    }
}

/// Why a mail could not be sent.
#[derive(Debug)]
pub enum MailError {
    /// An address is not a valid email address.
    Address(String),
    /// The mail could not be built.
    Message(String),
    /// The mail server could not be reached or refused the mail. Holds the
    /// server's answer as text.
    Server(String),
}

impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(reason) => write!(f, "email address: {reason}"),
            Self::Message(reason) => write!(f, "mail: {reason}"),
            Self::Server(answer) => write!(f, "mail server: {answer}"),
        }
    }
}

impl std::error::Error for MailError {}

/// Whether a mail host is this machine: `localhost` or a loopback address.
fn is_local_host(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

/// Send a sign-in code to an email address. `from_address` of the account and
/// `to_address` are plain addresses (`ian@example.org`), without a display name.
pub async fn send_sign_in_code(
    account: &MailAccount,
    to_address: &str,
    code: &str,
) -> Result<(), MailError> {
    if !code.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(MailError::Message(
            "the code is not letters and digits".into(),
        ));
    }
    let from: Address = account
        .from_address
        .parse()
        .map_err(|e| MailError::Address(format!("{}: {e}", account.from_address)))?;
    let to: Address = to_address
        .parse()
        .map_err(|e| MailError::Address(format!("{to_address}: {e}")))?;
    let envelope = Envelope::new(Some(from.clone()), vec![to.clone()])
        .map_err(|e| MailError::Message(e.to_string()))?;
    // Built by hand: lettre's message builder pulls in a crate (quoted_printable)
    // under a licence our check does not allow. Everything here is plain ASCII.
    let message = format!(
        "From: <{from}>\r\nTo: <{to}>\r\nDate: {}\r\nSubject: Your Heem sign-in code: {code}\r\n\
         MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: 7bit\r\n\r\n\
         Your Heem sign-in code is {code}.\r\n\r\nIt is valid for 10 minutes.\r\n",
        mail_date_now()
    );

    if account.security == MailSecurity::None && !is_local_host(&account.host) {
        return Err(MailError::Server(format!(
            "unencrypted mail is only allowed to this machine, not to {}",
            account.host
        )));
    }

    let builder = match account.security {
        MailSecurity::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&account.host),
        MailSecurity::StartTls => {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&account.host)
        }
        MailSecurity::None => Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
            &account.host,
        )),
    }
    .map_err(|e| MailError::Server(e.to_string()))?;
    let mut builder = builder.port(account.port);
    if !account.username.is_empty() {
        builder = builder.credentials(Credentials::new(
            account.username.clone(),
            account.password.clone(),
        ));
    }

    builder
        .build()
        .send_raw(&envelope, message.as_bytes())
        .await
        .map(|_| ())
        .map_err(|e| MailError::Server(e.to_string()))
}

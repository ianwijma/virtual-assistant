//! Outgoing mail: the account the server sends sign-in codes and digests from.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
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
    /// No encryption. An admin may choose this for any mail server; a warning
    /// is logged each time a mail is sent this way.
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
    /// The mail server could not be reached, or its answer did not come. Holds what
    /// went wrong as text. The mail may have gone out.
    Server(String),
    /// The mail server refused the mail or the sign-in: it did not go out.
    Refused {
        /// The server's answer.
        answer: String,
        /// Trying the same again will not help.
        is_permanent: bool,
    },
}

impl MailError {
    /// Whether the mail certainly did not go out.
    pub fn did_not_go_out(&self) -> bool {
        !matches!(self, Self::Server(_))
    }

    /// Whether trying the same again will not help.
    pub fn is_permanent(&self) -> bool {
        match self {
            Self::Address(_) | Self::Message(_) => true,
            Self::Server(_) => false,
            Self::Refused { is_permanent, .. } => *is_permanent,
        }
    }
}

impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(reason) => write!(f, "email address: {reason}"),
            Self::Message(reason) => write!(f, "mail: {reason}"),
            Self::Server(answer) | Self::Refused { answer, .. } => {
                write!(f, "mail server: {answer}")
            }
        }
    }
}

impl std::error::Error for MailError {}

/// Send a sign-in code to an email address. `from_address` of the account and
/// `to_address` are plain addresses (`ian@example.org`), without a display name.
pub async fn send_sign_in_code(
    account: &MailAccount,
    to_address: &str,
    code: &str,
) -> Result<(), MailError> {
    let subject = format!("Your Heem sign-in code: {code}");
    let text = format!("Your Heem sign-in code is {code}.\r\n\r\nIt is valid for 10 minutes.\r\n");
    send_code(account, to_address, code, "sign-in", &subject, &text).await
}

/// Send the code with which an admin confirms at a household tablet. The
/// addresses are as for [`send_sign_in_code`].
pub async fn send_confirmation_code(
    account: &MailAccount,
    to_address: &str,
    code: &str,
) -> Result<(), MailError> {
    let subject = format!("Your Heem confirmation code: {code}");
    let text = format!(
        "A Heem tablet at home asks an admin to confirm. The code is {code}.\r\n\r\n\
         It is valid for 10 minutes. If you did not ask for this, do nothing.\r\n"
    );
    send_code(account, to_address, code, "confirmation", &subject, &text).await
}

/// Send one mail that carries a code. `mail_name` names it in the log.
async fn send_code(
    account: &MailAccount,
    to_address: &str,
    code: &str,
    mail_name: &str,
    subject: &str,
    text: &str,
) -> Result<(), MailError> {
    if !code.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(MailError::Message(
            "the code is not letters and digits".into(),
        ));
    }
    // Everything here is plain ASCII.
    let rest = format!(
        "Subject: {subject}\r\n\
         MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: 7bit\r\n\r\n\
         {text}"
    );
    deliver(account, to_address, mail_name, &rest).await
}

/// A mail with words in it, as a plain text and as a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letter {
    /// The part of the Message-ID before the `@`: letters, digits and hyphens. The same for
    /// each try to send this letter.
    pub message_name: String,
    /// The subject, in plain ASCII.
    pub subject: String,
    /// The words for a mail program that shows no pages.
    pub plain_text: String,
    /// The page.
    pub html: String,
}

/// Send a letter. The addresses are as for [`send_sign_in_code`].
pub async fn send_letter(
    account: &MailAccount,
    to_address: &str,
    letter: &Letter,
) -> Result<(), MailError> {
    let is_one_line = |text: &str| text.chars().all(|c| c == ' ' || c.is_ascii_graphic());
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if !is_one_line(&letter.subject) || !letter.message_name.chars().all(is_name) {
        return Err(MailError::Message(
            "a header of the letter is not plain".into(),
        ));
    }
    let domain = account
        .from_address
        .rsplit_once('@')
        .map_or("localhost", |(_, domain)| domain);
    let name = &letter.message_name;
    // The letters are in base64, so no line of them can be the boundary.
    let rest = format!(
        "Subject: {}\r\nMessage-ID: <{name}@{domain}>\r\nAuto-Submitted: auto-generated\r\n\
         MIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"={name}\"\r\n\r\n\
         --={name}\r\n{}\r\n--={name}\r\n{}\r\n--={name}--\r\n",
        letter.subject,
        encoded_part("text/plain", &letter.plain_text),
        encoded_part("text/html", &letter.html),
    );
    deliver(account, to_address, "digest", &rest).await
}

/// One part of a letter, with its headers.
fn encoded_part(content_type: &str, text: &str) -> String {
    /// The longest line a mail may have in base64.
    const LINE: usize = 76;
    let encoded = STANDARD.encode(text);
    // Base64 is ASCII, so each piece is whole.
    let lines: Vec<_> = encoded
        .as_bytes()
        .chunks(LINE)
        .map(String::from_utf8_lossy)
        .collect();
    format!(
        "Content-Type: {content_type}; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}",
        lines.join("\r\n")
    )
}

/// Hand one mail to the mail server. `rest` is all after the first headers.
async fn deliver(
    account: &MailAccount,
    to_address: &str,
    mail_name: &str,
    rest: &str,
) -> Result<(), MailError> {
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
    // under a licence our check does not allow.
    let message = format!(
        "From: <{from}>\r\nTo: <{to}>\r\nDate: {}\r\n{rest}",
        mail_date_now()
    );

    if account.security == MailSecurity::None {
        tracing::warn!(
            "the {mail_name} mail is sent without encryption to {}",
            account.host
        );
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
        .map_err(|e| {
            if e.is_permanent() || e.is_transient() {
                MailError::Refused {
                    answer: e.to_string(),
                    is_permanent: e.is_permanent(),
                }
            } else {
                MailError::Server(e.to_string())
            }
        })
}

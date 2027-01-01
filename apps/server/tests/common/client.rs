//! A small test client for the `/connection` WebSocket.

#![allow(dead_code)] // each test file uses only some of these

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, WaitingDevices};
use heem_protocol::ids::{Credential, DeviceId, PersonId};
use heem_protocol::people::{InvitePerson, PersonInvited, Role};
use heem_protocol::session::{Capabilities, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::setup::{
    MailSecurity, SetupAiProvider, SetupHousehold, SetupMailAccount, SetupSaved,
};
use heem_protocol::signin::{
    AskToJoin, CodeSent, DeviceForm, DeviceKind, Granted, JoinApproved, Register, SignInAccepted,
    SignInCode, SignInEmail, WaitingForApproval,
};
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use heem_server::RunningServer;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message as Frame;

use super::SmtpSink;

/// How long the client waits for a message before it gives up.
const WAIT: Duration = Duration::from_secs(10);

/// What [`TestClient::next_frame`] got.
pub enum Received {
    /// A text message.
    Envelope(Envelope),
    /// A binary message.
    Binary(Vec<u8>),
    /// Nothing came in time.
    Quiet,
    /// The connection is closed.
    Closed,
}

/// One device's connection to the server.
pub struct TestClient {
    socket: WebSocketStream<TlsStream<TcpStream>>,
    ids: MessageIds,
    seen: Vec<String>,
    /// The certificate the server presented, in DER.
    pub server_certificate: Vec<u8>,
}

impl TestClient {
    /// Connect to the server on its HTTPS port, trusting only the given authority.
    pub async fn connect(server: &RunningServer) -> Self {
        Self::connect_to_port(server.https_addr.port(), &server.ca_certificate_pem).await
    }

    /// Connect to a port on this machine, trusting only the given authority.
    pub async fn connect_to_port(port: u16, ca_pem: &str) -> Self {
        Self::connect_to(IpAddr::from([127, 0, 0, 1]), port, ca_pem).await
    }

    /// Connect to an address and port, trusting only the given authority.
    pub async fn connect_to(address: IpAddr, port: u16, ca_pem: &str) -> Self {
        let mut roots = rustls::RootCertStore::empty();
        roots
            .add(CertificateDer::from_pem_slice(ca_pem.as_bytes()).expect("a certificate"))
            .expect("the authority is accepted");
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("protocol versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
        let tcp = TcpStream::connect((address, port)).await.expect("connect");
        let tls = tokio_rustls::TlsConnector::from(Arc::new(config))
            .connect(ServerName::try_from("localhost").unwrap(), tcp)
            .await
            .expect("the server's certificate is trusted");
        let server_certificate = tls
            .get_ref()
            .1
            .peer_certificates()
            .and_then(|certificates| certificates.first())
            .map(|certificate| certificate.as_ref().to_vec())
            .unwrap_or_default();
        let (socket, _) =
            tokio_tungstenite::client_async(format!("wss://localhost:{port}/connection"), tls)
                .await
                .expect("the WebSocket opens");
        Self {
            socket,
            ids: MessageIds::new(),
            seen: Vec::new(),
            server_certificate,
        }
    }

    /// Send a message. Gives its id.
    pub async fn send<M: Message>(&mut self, message: &M) -> MessageId {
        let id = self.ids.next();
        let text = Envelope::new(id, message).unwrap().to_json().unwrap();
        self.socket
            .send(Frame::text(text))
            .await
            .expect("the message is sent");
        id
    }

    /// Send a binary message (a frame of microphone sound).
    pub async fn send_binary(&mut self, bytes: Vec<u8>) {
        self.socket
            .send(Frame::binary(bytes))
            .await
            .expect("the frame is sent");
    }

    /// The next text or binary message, waiting at most `wait`.
    pub async fn next_frame(&mut self, wait: Duration) -> Received {
        loop {
            let frame = match tokio::time::timeout(wait, self.socket.next()).await {
                Err(_) => return Received::Quiet,
                Ok(frame) => frame,
            };
            match frame {
                Some(Ok(Frame::Text(text))) => {
                    let envelope = Envelope::from_json(text.as_str()).unwrap();
                    self.seen.push(envelope.kind.clone());
                    return Received::Envelope(envelope);
                }
                Some(Ok(Frame::Binary(bytes))) => return Received::Binary(bytes.to_vec()),
                Some(Ok(Frame::Close(_))) | Some(Err(_)) | None => return Received::Closed,
                Some(Ok(_)) => {}
            }
        }
    }

    /// The next envelope, or `None` when the connection is closed.
    pub async fn next_envelope(&mut self) -> Option<Envelope> {
        loop {
            let frame = tokio::time::timeout(WAIT, self.socket.next())
                .await
                .expect("the server answers in time")?;
            match frame {
                Ok(Frame::Text(text)) => {
                    let envelope = Envelope::from_json(text.as_str()).unwrap();
                    self.seen.push(envelope.kind.clone());
                    return Some(envelope);
                }
                Ok(Frame::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }

    /// Wait for the next message of a type. Other messages on the way are skipped
    /// (but remembered in [`TestClient::seen`]).
    pub async fn expect<M: Message>(&mut self) -> (M, Envelope) {
        loop {
            let envelope = self
                .next_envelope()
                .await
                .unwrap_or_else(|| panic!("the connection closed before {}", M::TYPE));
            if let Some(decoded) = envelope.decode::<M>() {
                return (decoded.expect("the body fits"), envelope);
            }
        }
    }

    /// Wait until the server closes the connection.
    pub async fn expect_closed(&mut self) {
        while self.next_envelope().await.is_some() {}
    }

    /// The types of every message received so far, in order.
    pub fn seen(&self) -> &[String] {
        &self.seen
    }

    /// Whether a message of this type was received.
    pub fn has_seen<M: Message>(&self) -> bool {
        self.seen.iter().any(|kind| kind == M::TYPE)
    }

    /// Send a message and wait for the answer of a type. One of that type that the
    /// server sent without being asked is skipped.
    pub async fn ask<Q: Message, A: Message>(&mut self, message: &Q) -> A {
        let id = self.send(message).await;
        let (answer, envelope) = loop {
            let (answer, envelope) = self.expect::<A>().await;
            if envelope.re.is_some() {
                break (answer, envelope);
            }
        };
        assert_eq!(envelope.re, Some(id), "{} answers the request", A::TYPE);
        answer
    }

    /// Say hello, with a credential or without, and wait for the welcome.
    pub async fn hello(&mut self, credential: Option<&Credential>) -> Welcome {
        self.ask(&Hello {
            version: PROTOCOL_VERSION,
            app_version: "test".to_string(),
            credential: credential.cloned(),
            capabilities: Capabilities::default(),
            time_zone: None,
        })
        .await
    }

    /// Point the server's mail account at the test mail server.
    pub async fn set_mail_account(&mut self, sink: &SmtpSink) {
        let _: SetupSaved = self
            .ask(&SetupMailAccount {
                host: "127.0.0.1".to_string(),
                port: sink.port,
                security: MailSecurity::None,
                username: String::new(),
                password: String::new(),
                from_address: "heem@example.org".to_string(),
            })
            .await;
    }

    /// Sign this connection in as a personal device with an emailed code.
    pub async fn sign_in_personal(&mut self, sink: &SmtpSink, email: &str) -> Granted {
        self.sign_in_personal_with(sink, email, Capabilities::default())
            .await
    }

    /// Like `sign_in_personal`, with the capabilities the device registers.
    pub async fn sign_in_personal_with(
        &mut self,
        sink: &SmtpSink,
        email: &str,
        capabilities: Capabilities,
    ) -> Granted {
        self.sign_in_personal_as(sink, email, DeviceForm::Desktop, capabilities)
            .await
    }

    /// Like `sign_in_personal_with`, with the form the device says it has.
    pub async fn sign_in_personal_as(
        &mut self,
        sink: &SmtpSink,
        email: &str,
        form: DeviceForm,
        capabilities: Capabilities,
    ) -> Granted {
        self.confirm_email(sink, email).await;
        self.ask(&Register {
            kind: DeviceKind::Personal,
            form,
            name: format!("{email} laptop"),
            room: None,
            capabilities,
            waiting_token: None,
            existing_device: None,
            confirms_online_device: false,
            browser_key: None,
        })
        .await
    }

    /// Have an emailed code accepted, and register nothing yet.
    pub async fn confirm_email(&mut self, sink: &SmtpSink, email: &str) {
        let mails_before = mail_count_to(sink, email);
        let _: CodeSent = self
            .ask(&SignInEmail {
                email: email.to_string(),
            })
            .await;
        // Once there is an admin the mail is sent after the answer. A person who signs in
        // a second device waits for the new mail, not the first.
        for _ in 0..100 {
            if mail_count_to(sink, email) > mails_before {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let code = code_sent_to(sink, email);
        let _: SignInAccepted = self
            .ask(&SignInCode {
                email: email.to_string(),
                code,
            })
            .await;
    }

    /// Ask to join as this household device, and have the admin approve it. Gives the
    /// waiting token.
    pub async fn ask_and_get_approved(
        &mut self,
        admin: &mut TestClient,
        register: &Register,
    ) -> String {
        let waiting: WaitingForApproval = self.ask(&asks_to_join(register)).await;
        admin.approve(waiting.match_number).await;
        let (approved, _) = self.expect::<JoinApproved>().await;
        assert_eq!(approved.waiting_token, waiting.waiting_token);
        approved.waiting_token
    }

    /// Become this household device: ask to join, be approved by the admin and register.
    pub async fn join_household(&mut self, admin: &mut TestClient, register: Register) -> Granted {
        let waiting_token = self.ask_and_get_approved(admin, &register).await;
        self.ask(&Register {
            waiting_token: Some(waiting_token),
            ..register
        })
        .await
    }

    /// Approve the request that shows this number, as an admin. Gives the request's id.
    pub async fn approve(&mut self, match_number: u8) -> DeviceId {
        let waiting: WaitingDevices = self.ask(&ListWaitingDevices {}).await;
        let request = waiting
            .devices
            .into_iter()
            .find(|request| request.match_number == match_number)
            .expect("the device waits");
        let _: DeviceDone = self
            .ask(&ApproveDevice {
                device: request.device.clone(),
            })
            .await;
        request.device
    }

    /// Invite a person, as an admin.
    pub async fn invite_person(&mut self, email: &str, role: Role) -> PersonId {
        let invited: PersonInvited = self
            .ask(&InvitePerson {
                email: email.to_string(),
                role,
            })
            .await;
        invited.person
    }
}

/// What a new household device registers with, before it has its waiting token.
pub fn household_device(form: DeviceForm, name: &str) -> Register {
    Register {
        kind: DeviceKind::Household,
        form,
        name: name.to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token: None,
        existing_device: None,
        confirms_online_device: false,
        browser_key: None,
    }
}

/// The announcement of a household device that registers like this.
pub fn asks_to_join(register: &Register) -> AskToJoin {
    AskToJoin {
        form: register.form,
        capabilities: register.capabilities.clone(),
        waiting_token: register.waiting_token.clone(),
    }
}

/// Finish the first set-up: choose the household's address and make its assistant.
/// No web app gets in before that.
pub async fn finish_set_up(admin: &mut TestClient) {
    let _: SetupSaved = admin
        .ask(&SetupHousehold {
            household_name: "Casa Test".to_string(),
            interface_language: "en".to_string(),
            time_zone: None,
            household_address: "casa.invalid".to_string(),
            household_address_confirmed: true,
        })
        .await;
    let _: SetupSaved = admin
        .ask(&SetupAiProvider {
            assistant_name: "Heem".to_string(),
            language: "en".to_string(),
            provider_name: "openrouter".to_string(),
            model_name: String::new(),
            api_key: "sk-test-key".to_string(),
            household_address: "casa.invalid".to_string(),
        })
        .await;
}

fn mail_count_to(sink: &SmtpSink, email: &str) -> usize {
    let to = format!("To: <{}>", email.to_lowercase());
    sink.messages()
        .iter()
        .filter(|mail| mail.contains(&to))
        .count()
}

/// The six digit code in the last mail sent to an address.
pub fn code_sent_to(sink: &SmtpSink, email: &str) -> String {
    let mail = sink
        .messages()
        .into_iter()
        .rev()
        .find(|mail| mail.contains(&format!("To: <{}>", email.to_lowercase())))
        .unwrap_or_else(|| panic!("a mail was sent to {email}"));
    let (_, after) = mail
        .split_once("sign-in code: ")
        .expect("the subject has the code");
    let code: String = after.chars().take(6).collect();
    assert!(code.chars().all(|c| c.is_ascii_digit()), "{code}");
    code
}

/// The SHA-256 of the public key of a DER certificate, as lowercase hex.
pub fn public_key_fingerprint(certificate: &[u8]) -> String {
    /// The content of the first element in the bytes, and the bytes after it, with
    /// the whole element too.
    fn element(bytes: &[u8]) -> (&[u8], &[u8], &[u8]) {
        let length_byte = bytes[1] as usize;
        let (header, length) = if length_byte < 0x80 {
            (2, length_byte)
        } else {
            let count = length_byte & 0x7f;
            let length = bytes[2..2 + count]
                .iter()
                .fold(0usize, |total, byte| (total << 8) | *byte as usize);
            (2 + count, length)
        };
        (
            &bytes[header..header + length],
            &bytes[header + length..],
            &bytes[..header + length],
        )
    }
    let (certificate_content, _, _) = element(certificate);
    let (tbs, _, _) = element(certificate_content);
    let mut rest = tbs;
    // Version (when present), serial, signature, issuer, validity, subject, then the key.
    let mut skipped = 0;
    let wanted = if rest[0] == 0xa0 { 6 } else { 5 };
    while skipped < wanted {
        rest = element(rest).1;
        skipped += 1;
    }
    let (_, _, public_key) = element(rest);
    use sha2::{Digest, Sha256};
    Sha256::digest(public_key)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

//! A small fake IMAP server for the tests, on a plain local port. It answers
//! what the client sends: CAPABILITY, LOGIN, SELECT, UID FETCH and LOGOUT. Any
//! login is accepted.

use std::sync::{Arc, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

const UID_VALIDITY: u32 = 7;

/// The ports of the fake servers. They speak plain, which a real mailbox never does.
static PLAIN_PORTS: Mutex<Vec<u16>> = Mutex::new(Vec::new());

/// Whether a fake server listens on this port.
pub fn is_plain_port(port: u16) -> bool {
    PLAIN_PORTS.lock().unwrap().contains(&port)
}

/// The inbox the fake server holds.
#[derive(Default)]
struct Inbox {
    /// The emails, by number, in order.
    emails: Vec<(u32, String)>,
}

/// A running fake IMAP server.
pub struct FakeImap {
    /// The local port it listens on.
    pub port: u16,
    inbox: Arc<Mutex<Inbox>>,
}

impl FakeImap {
    /// Start a server with an empty inbox.
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        PLAIN_PORTS.lock().unwrap().push(port);
        let inbox = Arc::new(Mutex::new(Inbox::default()));
        let served = inbox.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, served.clone()));
            }
        });
        Self { port, inbox }
    }

    /// Put an email in the inbox. Returns its number.
    pub fn add(&self, from: &str, subject: &str, body: &str) -> u32 {
        let mut inbox = self.inbox.lock().unwrap();
        let uid = inbox.emails.last().map_or(1, |(uid, _)| uid + 1);
        let text = format!(
            "From: {from}\r\nTo: bob@example.com\r\nSubject: {subject}\r\n\
             Message-ID: <{uid}@example.com>\r\nDate: Mon, 14 Dec 2026 10:00:00 +0000\r\n\
             \r\n{body}\r\n"
        );
        inbox.emails.push((uid, text));
        uid
    }
}

async fn serve(stream: TcpStream, inbox: Arc<Mutex<Inbox>>) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    if write.write_all(b"* OK fake imap ready\r\n").await.is_err() {
        return;
    }
    while let Ok(Some(line)) = lines.next_line().await {
        let mut words = line.splitn(3, ' ');
        let tag = words.next().unwrap_or_default().to_owned();
        let command = words.next().unwrap_or_default().to_ascii_uppercase();
        let rest = words.next().unwrap_or_default().to_owned();
        let reply = match command.as_str() {
            "CAPABILITY" => format!("* CAPABILITY IMAP4rev1\r\n{tag} OK done\r\n"),
            "LOGIN" => format!("{tag} OK LOGIN done\r\n"),
            "SELECT" => select(&tag, &inbox),
            "UID" => uid_fetch(&tag, &rest, &inbox),
            "LOGOUT" => {
                let _ = write
                    .write_all(format!("* BYE\r\n{tag} OK done\r\n").as_bytes())
                    .await;
                return;
            }
            _ => format!("{tag} BAD unknown command\r\n"),
        };
        if write.write_all(reply.as_bytes()).await.is_err() {
            return;
        }
    }
}

fn select(tag: &str, inbox: &Mutex<Inbox>) -> String {
    let inbox = inbox.lock().unwrap();
    let next = inbox.emails.last().map_or(1, |(uid, _)| uid + 1);
    format!(
        "* {} EXISTS\r\n* OK [UIDVALIDITY {UID_VALIDITY}]\r\n* OK [UIDNEXT {next}]\r\n\
         {tag} OK [READ-WRITE] done\r\n",
        inbox.emails.len()
    )
}

/// `UID FETCH <from>:* ...`. Like a real server, the last email answers when
/// it is lower than `from`.
fn uid_fetch(tag: &str, rest: &str, inbox: &Mutex<Inbox>) -> String {
    let inbox = inbox.lock().unwrap();
    let from: u32 = rest
        .split_whitespace()
        .nth(1)
        .and_then(|range| range.split(':').next())
        .and_then(|from| from.parse().ok())
        .unwrap_or(1);
    let mut answered: Vec<_> = inbox
        .emails
        .iter()
        .enumerate()
        .filter(|(_, (uid, _))| *uid >= from)
        .collect();
    if answered.is_empty()
        && let Some(last) = inbox.emails.len().checked_sub(1)
    {
        answered.push((last, &inbox.emails[last]));
    }
    let mut reply = String::new();
    for (at, (uid, text)) in answered {
        reply.push_str(&format!(
            "* {} FETCH (UID {uid} BODY[] {{{}}}\r\n{text})\r\n",
            at + 1,
            text.len()
        ));
    }
    reply.push_str(&format!("{tag} OK done\r\n"));
    reply
}

/// A small fake SMTP server that keeps every mail it is given. It accepts any
/// login.
pub struct FakeSmtp {
    /// The local port it listens on.
    pub port: u16,
    received: Arc<Mutex<Vec<String>>>,
}

impl FakeSmtp {
    /// Start a server with no mail.
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        PLAIN_PORTS.lock().unwrap().push(port);
        let received = Arc::new(Mutex::new(Vec::new()));
        let kept = received.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(talk(stream, kept.clone()));
            }
        });
        Self { port, received }
    }

    /// The text of every mail received so far, headers and body.
    pub fn messages(&self) -> Vec<String> {
        self.received.lock().unwrap().clone()
    }
}

async fn talk(stream: TcpStream, received: Arc<Mutex<Vec<String>>>) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    if write.write_all(b"220 fake smtp\r\n").await.is_err() {
        return;
    }
    let mut mail = String::new();
    let mut in_body = false;
    while let Ok(Some(line)) = lines.next_line().await {
        let answer: &[u8] = if in_body {
            if line == "." {
                in_body = false;
                received.lock().unwrap().push(std::mem::take(&mut mail));
                b"250 queued\r\n"
            } else {
                mail.push_str(&line);
                mail.push_str("\r\n");
                continue;
            }
        } else {
            let command = line.to_ascii_uppercase();
            if command.starts_with("EHLO") || command.starts_with("HELO") {
                b"250-fake\r\n250 AUTH PLAIN LOGIN\r\n"
            } else if command.starts_with("AUTH") {
                b"235 welcome\r\n"
            } else if command == "DATA" {
                in_body = true;
                b"354 go ahead\r\n"
            } else if command == "QUIT" {
                let _ = write.write_all(b"221 bye\r\n").await;
                return;
            } else {
                b"250 ok\r\n"
            }
        };
        if write.write_all(answer).await.is_err() {
            return;
        }
    }
}

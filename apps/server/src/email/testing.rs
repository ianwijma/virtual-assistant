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
    /// The criteria of every text search asked, as sent.
    text_searches: Vec<String>,
    /// How many fetches of a text still answer `NO`, as a server that fails
    /// for a while.
    text_fetch_failures: u32,
    /// Whether a text search waits for `release_searches` before it answers.
    searches_held: bool,
    /// How many text searches are waiting.
    searches_waiting: usize,
    /// Lets one waiting text search go on.
    search_gate: Arc<tokio::sync::Notify>,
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

    /// Put an email in the inbox. Returns its number. Each email is sent a
    /// day after the one before it.
    pub fn add(&self, from: &str, subject: &str, body: &str) -> u32 {
        let mut inbox = self.inbox.lock().unwrap();
        let uid = inbox.emails.last().map_or(1, |(uid, _)| uid + 1);
        let day = uid.min(28);
        let text = format!(
            "From: {from}\r\nTo: bob@example.com\r\nSubject: {subject}\r\n\
             Message-ID: <{uid}@example.com>\r\nDate: {day} Dec 2026 10:00:00 +0000\r\n\
             \r\n{body}\r\n"
        );
        inbox.emails.push((uid, text));
        uid
    }

    /// The criteria of every text search asked so far, as sent.
    pub fn text_searches(&self) -> Vec<String> {
        self.inbox.lock().unwrap().text_searches.clone()
    }

    /// Answer the next `count` fetches of a text with `NO`.
    pub fn fail_text_fetches(&self, count: u32) {
        self.inbox.lock().unwrap().text_fetch_failures = count;
    }

    /// Hold every text search until `release_search`.
    pub fn hold_searches(&self) {
        self.inbox.lock().unwrap().searches_held = true;
    }

    /// How many text searches are being held.
    pub fn searches_waiting(&self) -> usize {
        self.inbox.lock().unwrap().searches_waiting
    }

    /// Let one held text search go on.
    pub fn release_search(&self) {
        self.inbox.lock().unwrap().search_gate.notify_one();
    }
}

/// Whether the rest of a `UID` command is a text search.
fn is_text_search(rest: &str) -> bool {
    let mut words = rest.split_whitespace();
    words
        .next()
        .is_some_and(|word| word.eq_ignore_ascii_case("SEARCH"))
        && !words
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("UID"))
}

async fn serve(stream: TcpStream, inbox: Arc<Mutex<Inbox>>) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    if write.write_all(b"* OK fake imap ready\r\n").await.is_err() {
        return;
    }
    while let Ok(Some(mut line)) = lines.next_line().await {
        // A line that ends with a literal's length: say go ahead, and take
        // the literal from the next line as a quoted string.
        while let Some(length) = literal_length(&line) {
            if write.write_all(b"+ go ahead\r\n").await.is_err() {
                return;
            }
            let Ok(Some(next)) = lines.next_line().await else {
                return;
            };
            let (literal, rest) = next.split_at(length.min(next.len()));
            let start = line.rfind('{').unwrap_or(line.len());
            line = format!("{}\"{literal}\"{rest}", &line[..start]);
        }
        let mut words = line.splitn(3, ' ');
        let tag = words.next().unwrap_or_default().to_owned();
        let command = words.next().unwrap_or_default().to_ascii_uppercase();
        let rest = words.next().unwrap_or_default().to_owned();
        let reply = match command.as_str() {
            "CAPABILITY" => format!("* CAPABILITY IMAP4rev1\r\n{tag} OK done\r\n"),
            "LOGIN" => format!("{tag} OK LOGIN done\r\n"),
            "SELECT" => select(&tag, &inbox),
            "UID" => {
                let gate = {
                    let mut held = inbox.lock().unwrap();
                    (held.searches_held && is_text_search(&rest)).then(|| {
                        held.searches_waiting += 1;
                        held.search_gate.clone()
                    })
                };
                if let Some(gate) = gate {
                    gate.notified().await;
                    inbox.lock().unwrap().searches_waiting -= 1;
                }
                uid_command(&tag, &rest, &inbox)
            }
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

/// The length of the literal a line ends with, as in `TEXT {6}`.
fn literal_length(line: &str) -> Option<usize> {
    let open = line.rfind('{')?;
    line[open + 1..].strip_suffix('}')?.parse().ok()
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

/// Whether a number is in a set like `3`, `3:7` or `2,5:6`.
fn in_set(set: &str, uid: u32) -> bool {
    set.split(',').any(|part| match part.split_once(':') {
        Some((from, to)) => {
            from.parse::<u32>().is_ok_and(|from| from <= uid)
                && to.parse::<u32>().is_ok_and(|to| uid <= to)
        }
        None => part.parse::<u32>().is_ok_and(|number| number == uid),
    })
}

/// `UID SEARCH UID <set>` and `UID FETCH <set> ...`.
fn uid_command(tag: &str, rest: &str, inbox: &Mutex<Inbox>) -> String {
    let words: Vec<&str> = rest.split_whitespace().collect();
    match words
        .first()
        .map(|word| word.to_ascii_uppercase())
        .as_deref()
    {
        Some("SEARCH") if is_text_search(rest) => {
            // A text search: every quoted string must be in the email.
            let mut inbox = inbox.lock().unwrap();
            let criteria = rest["SEARCH".len()..].trim().to_owned();
            let quoted = quoted_strings(&criteria);
            let found: Vec<String> = inbox
                .emails
                .iter()
                .filter(|(_, text)| {
                    let text = text.to_ascii_lowercase();
                    quoted.iter().all(|word| text.contains(word.as_str()))
                })
                .map(|(uid, _)| uid.to_string())
                .collect();
            inbox.text_searches.push(criteria);
            format!("* SEARCH {}\r\n{tag} OK done\r\n", found.join(" "))
        }
        Some("SEARCH") => {
            let inbox = inbox.lock().unwrap();
            let set = words.get(2).copied().unwrap_or_default();
            let found: Vec<String> = inbox
                .emails
                .iter()
                .filter(|(uid, _)| in_set(set, *uid))
                .map(|(uid, _)| uid.to_string())
                .collect();
            format!("* SEARCH {}\r\n{tag} OK done\r\n", found.join(" "))
        }
        _ => uid_fetch(
            tag,
            words.get(1).copied().unwrap_or_default(),
            &words[2.min(words.len())..].join(" "),
            inbox,
        ),
    }
}

/// The quoted strings of a command, unescaped and in lower case.
fn quoted_strings(command: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut word = String::new();
        while let Some(c) = chars.next() {
            match c {
                '\\' => word.extend(chars.next()),
                '"' => break,
                c => word.push(c),
            }
        }
        found.push(word.to_ascii_lowercase());
    }
    found
}

/// `UID FETCH <set> <items>`: the emails whose number is in the set, with the
/// header (`BODY.PEEK[HEADER]`) and the text (`BODY.PEEK[TEXT]<0.limit>`) the
/// items ask for.
fn uid_fetch(tag: &str, set: &str, items: &str, inbox: &Mutex<Inbox>) -> String {
    let mut inbox = inbox.lock().unwrap();
    if items.contains("BODY.PEEK[TEXT]") && inbox.text_fetch_failures > 0 {
        inbox.text_fetch_failures -= 1;
        return format!("{tag} NO try again later\r\n");
    }
    let answered: Vec<_> = inbox
        .emails
        .iter()
        .enumerate()
        .filter(|(_, (uid, _))| in_set(set, *uid))
        .collect();
    let mut reply = String::new();
    let limit = items
        .split_once("<0.")
        .and_then(|(_, rest)| rest.split_once('>'))
        .and_then(|(limit, _)| limit.parse::<usize>().ok());
    for (at, (uid, text)) in answered {
        let split = text.find("\r\n\r\n").map_or(text.len(), |at| at + 4);
        let (head, body) = text.split_at(split);
        let mut parts = String::new();
        if items.contains("BODY.PEEK[HEADER]") {
            parts.push_str(&format!(
                " RFC822.SIZE {} BODY[HEADER] {{{}}}\r\n{head}",
                text.len(),
                head.len()
            ));
        }
        if items.contains("BODY.PEEK[TEXT]") {
            let body = &body[..limit.map_or(body.len(), |limit| limit.min(body.len()))];
            parts.push_str(&format!(" BODY[TEXT]<0> {{{}}}\r\n{body}", body.len()));
        }
        reply.push_str(&format!("* {} FETCH (UID {uid}{parts})\r\n", at + 1));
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
    commands: Arc<Mutex<Vec<String>>>,
    mood: Arc<Mutex<SmtpMood>>,
}

/// What the fake SMTP server does with a whole mail.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SmtpMood {
    /// It takes it.
    Takes,
    /// It refuses it, and keeps nothing.
    Refuses,
    /// It closes the connection without an answer.
    HangsUp,
    /// It takes the connection and never says a word.
    NeverGreets,
    /// It takes the whole mail and says no more, with the connection open.
    FallsSilent,
    /// It gives one answer too many after the sign-in, so every later one is read a
    /// step late, and it refuses the mail.
    SpeaksTwice,
    /// It refuses the sign-in.
    RefusesSignIn,
}

impl FakeSmtp {
    /// Start a server with no mail.
    pub async fn start() -> Self {
        let server = Self::start_like_a_real_one().await;
        PLAIN_PORTS.lock().unwrap().push(server.port);
        server
    }

    /// Start one that is reached as a real mail server is: only encrypted. It offers
    /// no encryption, so nothing may be sent to it.
    pub async fn start_like_a_real_one() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let commands = Arc::new(Mutex::new(Vec::new()));
        let noted = commands.clone();
        let kept = received.clone();
        let mood = Arc::new(Mutex::new(SmtpMood::Takes));
        let shown_mood = mood.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(talk(
                    stream,
                    kept.clone(),
                    noted.clone(),
                    shown_mood.clone(),
                ));
            }
        });
        Self {
            port,
            received,
            commands,
            mood,
        }
    }

    /// The first word of every command so far, such as `EHLO`.
    pub fn commands(&self) -> Vec<String> {
        self.commands.lock().unwrap().clone()
    }

    /// Change what it does with a mail from now on.
    pub fn set_mood(&self, mood: SmtpMood) {
        *self.mood.lock().unwrap() = mood;
    }

    /// The text of every mail received so far, headers and body.
    pub fn messages(&self) -> Vec<String> {
        self.received.lock().unwrap().clone()
    }
}

async fn talk(
    stream: TcpStream,
    received: Arc<Mutex<Vec<String>>>,
    commands: Arc<Mutex<Vec<String>>>,
    mood: Arc<Mutex<SmtpMood>>,
) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    if *mood.lock().unwrap() == SmtpMood::NeverGreets {
        // Until the client gives up.
        while let Ok(Some(_)) = lines.next_line().await {}
        return;
    }
    if write.write_all(b"220 fake smtp\r\n").await.is_err() {
        return;
    }
    let mut mail = String::new();
    let mut in_body = false;
    while let Ok(Some(line)) = lines.next_line().await {
        let answer: &[u8] = if in_body {
            if line == "." {
                in_body = false;
                let whole = std::mem::take(&mut mail);
                let now = *mood.lock().unwrap();
                match now {
                    SmtpMood::Takes => {
                        received.lock().unwrap().push(whole);
                        b"250 queued\r\n"
                    }
                    SmtpMood::Refuses | SmtpMood::SpeaksTwice | SmtpMood::RefusesSignIn => {
                        b"554 no\r\n"
                    }
                    SmtpMood::HangsUp => return,
                    SmtpMood::NeverGreets | SmtpMood::FallsSilent => continue,
                }
            } else {
                mail.push_str(&line);
                mail.push_str("\r\n");
                continue;
            }
        } else {
            let command = line.to_ascii_uppercase();
            if let Some(word) = command.split_whitespace().next() {
                commands.lock().unwrap().push(word.to_owned());
            }
            let now = *mood.lock().unwrap();
            if command.starts_with("EHLO") || command.starts_with("HELO") {
                b"250-fake\r\n250 AUTH PLAIN LOGIN\r\n"
            } else if command.starts_with("AUTH") {
                match now {
                    SmtpMood::SpeaksTwice => b"235 welcome\r\n250 and welcome again\r\n",
                    SmtpMood::RefusesSignIn => b"535 wrong password\r\n",
                    _ => b"235 welcome\r\n",
                }
            } else if command == "DATA" {
                in_body = true;
                b"354 go ahead\r\n"
            } else if command == "QUIT" {
                // Without a goodbye, as some real servers do.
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

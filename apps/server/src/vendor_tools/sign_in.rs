//! Signing in to a vendor's tool through the tool's own sign-in. The tool keeps
//! the credential in its own home folder. The server never reads it: it only
//! asks the tool whether someone is signed in, and takes the yes or no.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use heem_protocol::vendor_tools::VendorToolName;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::releases::home_variable;

/// How long the tool may take to answer whether someone is signed in.
const STATUS_TIMEOUT: Duration = Duration::from_secs(15);

/// What the person needs to sign in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInPrompt {
    pub link: String,
    /// The code the person types on the page, when the vendor gives one.
    pub user_code: Option<String>,
    /// Whether the page gives a code that the person pastes back.
    pub needs_pasted_code: bool,
}

/// Reads the tool's output, line by line, until it holds what the person needs.
pub struct PromptReader {
    tool: VendorToolName,
    link: Option<String>,
    code_comes_next: bool,
    /// The prompt was given. Later output is ignored.
    done: bool,
}

impl PromptReader {
    pub fn new(tool: VendorToolName) -> Self {
        Self {
            tool,
            link: None,
            code_comes_next: false,
            done: false,
        }
    }

    /// Take the next line of output. Gives the prompt once, when it is
    /// complete. Later lines give `None`.
    ///
    /// Claude Code prints the link, then waits for the pasted code. Codex
    /// prints the link, then the one-time code on the line after the words
    /// "one-time code", then a safety warning that is not the code.
    pub fn feed(&mut self, line: &str) -> Option<SignInPrompt> {
        if self.done {
            return None;
        }
        let line = strip_escape_codes(line);
        let line = line.trim();
        let prompt = match self.tool {
            VendorToolName::ClaudeCode => Some(SignInPrompt {
                link: first_link(line)?,
                user_code: None,
                needs_pasted_code: true,
            }),
            VendorToolName::Codex => {
                if self.link.is_none() {
                    self.link = first_link(line);
                    return None;
                }
                if self.code_comes_next && !line.is_empty() {
                    Some(SignInPrompt {
                        link: self.link.clone()?,
                        user_code: Some(line.to_string()),
                        needs_pasted_code: false,
                    })
                } else {
                    if line.contains("one-time code") {
                        self.code_comes_next = true;
                    }
                    None
                }
            }
        };
        self.done = prompt.is_some();
        prompt
    }
}

fn first_link(line: &str) -> Option<String> {
    line.split_whitespace()
        .find(|word| word.starts_with("https://"))
        .map(str::to_string)
}

/// The text without terminal colour codes.
pub fn strip_escape_codes(text: &str) -> String {
    let mut stripped = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != '\u{1b}' {
            stripped.push(character);
            continue;
        }
        // `ESC [ ... letter`
        if characters.next() == Some('[') {
            for next in characters.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    stripped
}

/// A running sign-in of a tool.
pub struct SignInProcess {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl SignInProcess {
    /// Start the tool's sign-in with the tool's home folder. Gives the process
    /// and the lines it prints.
    pub fn spawn(
        tool: VendorToolName,
        program: &Path,
        home: &Path,
    ) -> std::io::Result<(Self, UnboundedReceiver<String>)> {
        let mut command = Command::new(program);
        match tool {
            VendorToolName::ClaudeCode => command.args(["auth", "login", "--claudeai"]),
            VendorToolName::Codex => command.args(["login", "--device-auth"]),
        };
        let mut child = command
            .env(home_variable(tool), home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let (sender, lines) = unbounded_channel();
        if let Some(stdout) = child.stdout.take() {
            read_lines(stdout, sender.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            read_lines(stderr, sender);
        }
        Ok((
            Self {
                stdin: child.stdin.take(),
                child,
            },
            lines,
        ))
    }

    /// Give the tool the code the person pasted.
    pub async fn send_code(&mut self, code: &str) -> std::io::Result<()> {
        let Some(stdin) = self.stdin.as_mut() else {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        };
        stdin.write_all(code.trim().as_bytes()).await?;
        stdin.write_all(b"\n").await?;
        stdin.flush().await
    }

    /// Wait for the tool to end. `true` when it ended well.
    pub async fn wait(&mut self) -> bool {
        self.child
            .wait()
            .await
            .map(|status| status.success())
            .unwrap_or(false)
    }

    /// Stop the tool.
    pub async fn stop(&mut self) {
        let _ = self.child.kill().await;
    }
}

fn read_lines<R>(stream: R, sender: tokio::sync::mpsc::UnboundedSender<String>)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
}

/// Whether someone is signed in to the tool, asked from the tool. Only the yes
/// or no is read, never the account. `None` when the tool did not answer.
pub async fn is_signed_in(tool: VendorToolName, program: &Path, home: &Path) -> Option<bool> {
    let mut command = Command::new(program);
    match tool {
        VendorToolName::ClaudeCode => command.args(["auth", "status", "--json"]),
        VendorToolName::Codex => command.args(["login", "status"]),
    };
    let output = tokio::time::timeout(
        STATUS_TIMEOUT,
        command
            .env(home_variable(tool), home)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    match tool {
        VendorToolName::ClaudeCode => {
            let status: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
            status.get("loggedIn")?.as_bool()
        }
        VendorToolName::Codex => Some(output.status.success()),
    }
}

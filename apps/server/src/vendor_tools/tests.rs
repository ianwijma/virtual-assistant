use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use heem_core::fakes::FakeClock;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::vendor_tools::{
    InstallStage, SignInStage, VendorToolName, VendorToolRefused, VendorToolSignIn,
    VendorToolSignInCode, VendorToolStateChanged, VendorToolsList,
};
use heem_protocol::{Envelope, Message, MessageId};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::install::{ReleaseSource, install_release, sha256_of_file};
use super::releases::{Packaging, Release};
use super::sign_in::{PromptReader, SignInPrompt};
use super::store::InstalledTool;
use super::{SignInCommand, SignInSession, VendorTools};
use crate::connection::{Command, ConnectionId, Registry};
use crate::db::Database;

/// A source that serves the bytes it is given, without a network.
struct FakeSource {
    bytes: Vec<u8>,
    release: Release,
}

#[async_trait]
impl ReleaseSource for FakeSource {
    fn release(&self, _tool: VendorToolName) -> Option<Release> {
        Some(self.release.clone())
    }

    async fn download(
        &self,
        _address: &str,
        destination: &Path,
        progress: &(dyn Fn(u8) + Send + Sync),
    ) -> Result<(), String> {
        std::fs::write(destination, &self.bytes).map_err(|error| error.to_string())?;
        progress(100);
        Ok(())
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn fake_source(bytes: &[u8], pinned_sha256: String, packaging: Packaging) -> FakeSource {
    FakeSource {
        bytes: bytes.to_vec(),
        release: Release {
            version: super::fixed_version(VendorToolName::ClaudeCode).to_string(),
            download_address: "https://example.invalid/release".to_string(),
            sha256: pinned_sha256,
            packaging,
        },
    }
}

/// The connection `build_tools` opens.
const CONNECTION: ConnectionId = 0;

fn actor(role: Role) -> Actor {
    Actor {
        device: DeviceId("d1".into()),
        person: Some(PersonId("ann".into())),
        role: Some(role),
    }
}

fn build_tools(
    source: FakeSource,
) -> (
    Arc<VendorTools>,
    UnboundedReceiver<Command>,
    tempfile::TempDir,
) {
    let registry = Arc::new(Registry::new());
    let (commands, replies) = unbounded_channel();
    let connection = registry.register(commands);
    assert_eq!(connection, CONNECTION, "the first connection of a registry");
    registry.set_device(connection, DeviceId("d1".into()));
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1000)));
    let data_dir = tempfile::tempdir().unwrap();
    let tools = Arc::new(VendorTools::new(
        Database::open_in_memory().unwrap(),
        registry,
        clock,
        Arc::new(source),
        data_dir.path().to_path_buf(),
    ));
    (tools, replies, data_dir)
}

fn next_reply(replies: &mut UnboundedReceiver<Command>) -> Envelope {
    match replies.try_recv().unwrap() {
        Command::Send(envelope) => envelope,
        other => panic!("not a reply: {other:?}"),
    }
}

fn envelope<M: Message>(message: &M) -> Envelope {
    Envelope::new(MessageId(1), message).unwrap()
}

#[tokio::test]
async fn a_wrong_archive_is_refused_and_leaves_nothing() {
    let source = fake_source(
        b"the real release",
        sha256_hex(b"another"),
        Packaging::Program,
    );
    let folder = tempfile::tempdir().unwrap();
    let release = source.release.clone();
    let result = install_release(
        &source,
        VendorToolName::ClaudeCode,
        &release,
        folder.path(),
        &|_| {},
    )
    .await;
    assert!(result.unwrap_err().contains("checksum"));
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn an_install_records_the_tool_and_a_wrong_checksum_fails_it() {
    let program = b"#!/bin/sh\nexit 1\n";
    let (tools, _replies, data_dir) = build_tools(fake_source(
        program,
        sha256_hex(program),
        Packaging::Program,
    ));
    let tool = VendorToolName::ClaudeCode;
    let state = tools.state(tool).unwrap();
    assert_eq!(state.install, InstallStage::NotInstalled);
    assert_eq!(state.installed_version, None);
    assert!(state.sign_in_warning.is_some());

    let (release, first_state) = tools.begin_install(tool, false).unwrap();
    assert_eq!(
        first_state.install,
        InstallStage::Downloading { percent: 0 }
    );
    assert_eq!(
        tools.state(tool).unwrap().install,
        InstallStage::Downloading { percent: 0 }
    );
    tools
        .finish_install(tool, release, CONNECTION)
        .await
        .unwrap();
    let state = tools.state(tool).unwrap();
    assert_eq!(state.install, InstallStage::Installed);
    assert_eq!(state.installed_version.as_deref(), Some("2.1.348"));
    let installed = tools.store.installed(tool).unwrap().unwrap();
    assert_eq!(installed.download_sha256, sha256_hex(program));
    assert_eq!(
        sha256_of_file(Path::new(&installed.binary_path)).unwrap(),
        sha256_hex(program)
    );
    assert!(
        Path::new(&installed.binary_path).starts_with(data_dir.path().join("tools")),
        "the program is installed in the data folder"
    );
    // Installed already: an install is refused, an update has nothing to do.
    assert!(tools.begin_install(tool, false).is_err());
    assert!(tools.begin_install(tool, true).is_err());

    // A source whose bytes do not match the pin ends in Failed and stores nothing.
    let (tools, _replies, _data_dir) = build_tools(fake_source(
        program,
        sha256_hex(b"something else"),
        Packaging::Program,
    ));
    let (release, _) = tools.begin_install(tool, false).unwrap();
    tools
        .finish_install(tool, release, CONNECTION)
        .await
        .unwrap();
    let state = tools.state(tool).unwrap();
    assert!(matches!(state.install, InstallStage::Failed { .. }));
    assert_eq!(state.installed_version, None);
}

/// A status check on a tool whose home folder is missing leaves a private one,
/// also when the tool makes the folder itself, with the umask, as Claude Code does.
#[cfg(unix)]
#[tokio::test]
async fn a_status_check_leaves_a_private_home_folder() {
    use std::os::unix::fs::PermissionsExt;
    let program =
        b"#!/bin/sh\nmkdir -p -m 0775 \"$CLAUDE_CONFIG_DIR\"\necho '{\"loggedIn\":false}'\n";
    let (tools, _replies, data_dir) = build_tools(fake_source(
        program,
        sha256_hex(program),
        Packaging::Program,
    ));
    let tool = VendorToolName::ClaudeCode;
    let (release, _) = tools.begin_install(tool, false).unwrap();
    tools
        .finish_install(tool, release, CONNECTION)
        .await
        .unwrap();
    let home = data_dir.path().join("tools/claude_code/home");
    std::fs::remove_dir_all(&home).unwrap();

    tools.refresh_sign_in(tool).await.unwrap();

    let mode = std::fs::metadata(&home).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    assert!(crate::files::create_private_dir(&home).is_ok());
}

#[tokio::test]
async fn a_failing_database_write_leaves_the_install_retryable() {
    let program = b"#!/bin/sh\nexit 1\n";
    let (tools, mut replies, data_dir) = build_tools(fake_source(
        program,
        sha256_hex(program),
        Packaging::Program,
    ));
    let tool = VendorToolName::ClaudeCode;
    // Make every write fail; reads still work.
    tools
        .store
        .database()
        .with(|connection| {
            connection.execute_batch(
                "CREATE TRIGGER refuse_writes BEFORE INSERT ON vendor_tool_installs \
                 BEGIN SELECT RAISE(ABORT, 'refused'); END",
            )
        })
        .unwrap();

    let (release, _) = tools.begin_install(tool, false).unwrap();
    tools
        .finish_install(tool, release, CONNECTION)
        .await
        .unwrap();
    let live_install = tools.live.lock().unwrap()[super::index(tool)]
        .install
        .clone();
    assert!(matches!(live_install, Some(InstallStage::Failed { .. })));
    // The failure was told to the device.
    let mut told_failure = false;
    while let Ok(Command::Send(envelope)) = replies.try_recv() {
        if let Some(Ok(changed)) = envelope.decode::<VendorToolStateChanged>() {
            told_failure |= matches!(changed.state.install, InstallStage::Failed { .. });
        }
    }
    assert!(told_failure);
    // The program that was placed is removed, and another try is not refused as busy.
    assert!(!data_dir.path().join("tools/claude_code/2.1.348").exists());
    assert!(tools.begin_install(tool, false).is_ok());
}

#[tokio::test]
async fn a_failing_read_leaves_the_tool_retryable() {
    let program = b"#!/bin/sh\nexit 1\n";
    let (tools, _replies, _data_dir) = build_tools(fake_source(
        program,
        sha256_hex(program),
        Packaging::Program,
    ));
    let tool = VendorToolName::ClaudeCode;
    // Make every read fail, then let them work again.
    tools
        .store
        .database()
        .with(|connection| {
            connection.execute_batch("ALTER TABLE vendor_tool_installs RENAME TO moved_away")
        })
        .unwrap();
    assert!(tools.begin_install(tool, false).is_err());
    assert!(
        tools.live.lock().unwrap()[super::index(tool)]
            .install
            .is_none()
    );
    tools
        .store
        .database()
        .with(|connection| {
            connection.execute_batch("ALTER TABLE moved_away RENAME TO vendor_tool_installs")
        })
        .unwrap();
    assert!(tools.begin_install(tool, false).is_ok());
}

#[tokio::test]
async fn a_gzipped_tar_is_unpacked_to_the_program() {
    let mut tar_bytes = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_bytes);
        let mut header = tar::Header::new_gnu();
        let program = b"codex program";
        header.set_size(program.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "codex-x86_64-unknown-linux-musl", &program[..])
            .unwrap();
        builder.finish().unwrap();
    }
    let mut gzipped = Vec::new();
    {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(&mut gzipped, flate2::Compression::fast());
        encoder.write_all(&tar_bytes).unwrap();
        encoder.finish().unwrap();
    }
    let source = fake_source(&gzipped, sha256_hex(&gzipped), Packaging::GzippedTar);
    let release = source.release.clone();
    let folder = tempfile::tempdir().unwrap();
    let placed = install_release(
        &source,
        VendorToolName::Codex,
        &release,
        folder.path(),
        &|_| {},
    )
    .await
    .unwrap();
    assert_eq!(
        std::fs::read(&placed.binary_path).unwrap(),
        b"codex program"
    );
    assert!(placed.binary_path.ends_with("2.1.348/codex"));
}

#[tokio::test]
async fn a_member_is_refused() {
    let (tools, mut replies, _data_dir) =
        build_tools(fake_source(b"x", sha256_hex(b"x"), Packaging::Program));
    let handled = tools
        .handle(
            &actor(Role::Member),
            CONNECTION,
            &envelope(&VendorToolsList {}),
        )
        .await
        .unwrap();
    assert!(handled);
    assert_eq!(next_reply(&mut replies).kind, "permission.denied");
}

#[tokio::test]
async fn a_stale_sign_in_attempt_is_refused() {
    let (tools, mut replies, _data_dir) =
        build_tools(fake_source(b"x", sha256_hex(b"x"), Packaging::Program));
    let tool = VendorToolName::ClaudeCode;
    // A sign-in that waits for a pasted code, without a real process behind it.
    let (commands, mut tool_commands) = unbounded_channel();
    {
        let mut live = tools.live.lock().unwrap();
        live[super::index(tool)].session = Some(SignInSession {
            sign_in_attempt_id: "current".to_string(),
            commands,
        });
        live[super::index(tool)].sign_in = SignInStage::Waiting {
            sign_in_attempt_id: "current".to_string(),
            link: Some("https://example.invalid/sign-in".to_string()),
            user_code: None,
            needs_pasted_code: true,
        };
    }
    let code = |attempt: &str| {
        envelope(&VendorToolSignInCode {
            tool_name: tool,
            sign_in_attempt_id: attempt.to_string(),
            pasted_code: "abc#def".to_string(),
        })
    };

    tools
        .handle(&actor(Role::Admin), CONNECTION, &code("old"))
        .await
        .unwrap();
    let refused = next_reply(&mut replies)
        .decode::<VendorToolRefused>()
        .unwrap()
        .unwrap();
    assert!(refused.reason.contains("not the current one"));
    assert!(
        tool_commands.try_recv().is_err(),
        "the stale code reached the tool"
    );

    tools
        .handle(&actor(Role::Admin), CONNECTION, &code("current"))
        .await
        .unwrap();
    next_reply(&mut replies)
        .decode::<VendorToolStateChanged>()
        .unwrap()
        .unwrap();
    assert!(matches!(
        tool_commands.try_recv().unwrap(),
        SignInCommand::Code(code) if code == "abc#def"
    ));
}

#[tokio::test]
async fn a_sign_in_during_a_download_is_refused() {
    let program = b"#!/bin/sh\nexit 1\n";
    let (tools, mut replies, _data_dir) = build_tools(fake_source(
        program,
        sha256_hex(program),
        Packaging::Program,
    ));
    let tool = VendorToolName::ClaudeCode;
    let (release, _) = tools.begin_install(tool, false).unwrap();
    tools
        .finish_install(tool, release, CONNECTION)
        .await
        .unwrap();
    while replies.try_recv().is_ok() {}

    // The installed version is an older one, so an update is not refused for
    // being at the fixed version.
    let installed = tools.store.installed(tool).unwrap().unwrap();
    tools
        .store
        .record(
            tool,
            &InstalledTool {
                installed_version: "0.0.1".to_string(),
                ..installed
            },
        )
        .unwrap();

    // An update is running: its mark is set, and a sign-in is refused.
    tools.live.lock().unwrap()[super::index(tool)].install =
        Some(InstallStage::Downloading { percent: 40 });
    tools
        .handle(
            &actor(Role::Admin),
            CONNECTION,
            &envelope(&VendorToolSignIn { tool_name: tool }),
        )
        .await
        .unwrap();
    let refused = next_reply(&mut replies)
        .decode::<VendorToolRefused>()
        .unwrap()
        .unwrap();
    assert_eq!(
        refused.reason,
        "An install or update is running. Wait for it to finish."
    );
    assert!(
        tools.live.lock().unwrap()[super::index(tool)]
            .session
            .is_none()
    );

    // A sign-in that waits: an update is refused.
    let (commands, _tool_commands) = unbounded_channel();
    {
        let mut live = tools.live.lock().unwrap();
        live[super::index(tool)].install = None;
        live[super::index(tool)].session = Some(SignInSession {
            sign_in_attempt_id: "current".to_string(),
            commands,
        });
    }
    assert_eq!(
        tools.begin_install(tool, true).err().as_deref(),
        Some("A sign-in is running. Wait for it or cancel it first.")
    );
}

#[test]
fn the_sign_in_prompt_is_read_from_each_tools_output() {
    let mut claude = PromptReader::new(VendorToolName::ClaudeCode);
    assert_eq!(claude.feed("Opening browser to sign in\u{2026}"), None);
    assert_eq!(
        claude.feed("https://claude.ai/oauth/authorize?code=true&client_id=x"),
        Some(SignInPrompt {
            link: "https://claude.ai/oauth/authorize?code=true&client_id=x".to_string(),
            user_code: None,
            needs_pasted_code: true,
        })
    );

    let mut codex = PromptReader::new(VendorToolName::Codex);
    // The real output of `codex login --device-auth` (0.174.0), code changed.
    // A safety warning follows the code and must not be read as the code.
    let output = [
        "",
        "Welcome to Codex [v\u{1b}[90m0.174.0\u{1b}[0m]",
        "\u{1b}[90mOpenAI's command-line coding agent\u{1b}[0m",
        "",
        "Follow these steps to sign in with ChatGPT using device code authorization:",
        "",
        "1. Open this link in your browser and sign in to your account",
        "   \u{1b}[94mhttps://auth.openai.com/codex/device\u{1b}[0m",
        "",
        "2. Enter this one-time code \u{1b}[90m(expires in 15 minutes)\u{1b}[0m",
        "   \u{1b}[94m9IMD-6GAPW\u{1b}[0m",
        "",
        "\u{1b}[90mContinue only if you started this login in Codex. If a website or another person gave you this code, cancel.\u{1b}[0m",
        "",
    ];
    let prompts: Vec<_> = output.iter().filter_map(|line| codex.feed(line)).collect();
    assert_eq!(
        prompts,
        vec![SignInPrompt {
            link: "https://auth.openai.com/codex/device".to_string(),
            user_code: Some("9IMD-6GAPW".to_string()),
            needs_pasted_code: false,
        }]
    );
}

/// An assistant's turn through a vendor's tool, with a scripted backend.
mod vendor_turns {
    use std::collections::{BTreeSet, VecDeque};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use futures::StreamExt;
    use heem_core::fakes::{FakeClock, FakePermissionCheck, FakeTool};
    use heem_core::ports::clock::Clock;
    use heem_core::ports::conversation_backend::{
        BackendAbilities, BackendCheck, BackendConversationId, BackendEvent, BackendQuestionId,
        Compaction, ConversationBackend, LoopRunner, OpenConversation, ProcessShare, ThrowAway,
        ToolAccess, ToolServerAccess, TurnEndReason, TurnInput, TurnMark,
    };
    use heem_core::ports::permission::{Actor, Risk, Role};
    use heem_core::ports::tool::{Tool, ToolSpec};
    use heem_core::ports::{PortError, Stream, boxed};
    use heem_modules::gateway::AssistantModules;
    use heem_modules::{Caller, Gateway};
    use heem_protocol::Envelope;
    use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
    use heem_protocol::session::Capabilities;
    use heem_protocol::vendor_tools::VendorToolName;
    use heem_protocol::voice::{Speaker, Typed, VoiceText};
    use serde_json::json;

    use crate::assistants::{Assistant, AssistantStore, NewAssistant};
    use crate::conversation::{
        AiProviders, Conversations, FAILED_SENTENCE, ReplySink, ToolInputWatcher, TurnOrigin,
        VendorTurnStart, VendorTurns, WatchedTurn,
    };
    use crate::db::Database;
    use crate::vault::Vault;
    use crate::vendor_tools::sessions::VendorSessionStore;
    use crate::vendor_tools::tool_server::ToolServer;
    use crate::vendor_tools::turns::{BackendSource, ServerVendorTurns};

    /// A backend that plays one scripted turn per `start_turn` and records
    /// what it was given.
    #[derive(Default)]
    struct ScriptedBackend {
        turns: Mutex<VecDeque<Vec<BackendEvent>>>,
        opens: Mutex<Vec<OpenConversation>>,
        inputs: Mutex<Vec<String>>,
        /// Set: a turn gives no event at all.
        hang: AtomicBool,
        /// Set: a turn of a resumed session calls this tool through the tool
        /// server, then the backend refuses to resume the session.
        call_then_refuse_resume: Mutex<Option<String>>,
        /// Set: an open that resumes a session is refused, as Codex does
        /// for a thread it has no record of.
        refuse_resume_on_open: AtomicBool,
        /// Set: a turn speaks, then runs until it is interrupted, and ends a
        /// little after the interrupt returned, as Claude Code does.
        end_after_interrupt: AtomicBool,
        interrupted: Arc<tokio::sync::Notify>,
        /// A turn is running: another is refused.
        running: Arc<AtomicBool>,
        /// Set: closing a conversation takes a while.
        slow_close: AtomicBool,
        /// How many conversations were closed.
        closed: AtomicUsize,
    }

    impl ScriptedBackend {
        fn script(&self, turn: Vec<BackendEvent>) {
            self.turns.lock().unwrap().push_back(turn);
        }
    }

    #[async_trait::async_trait]
    impl ConversationBackend for ScriptedBackend {
        fn abilities(&self) -> BackendAbilities {
            BackendAbilities {
                loop_runner: LoopRunner::Vendor,
                throw_away: ThrowAway::No,
                copy: false,
                replaces_vendor_prompt: true,
                compaction: Compaction::Vendor,
                tool_access: ToolAccess::ToolServer,
                conversations_per_process: ProcessShare::One,
                prepared_turns: false,
            }
        }

        async fn check(&self) -> Result<BackendCheck, PortError> {
            Ok(BackendCheck {
                installed_version: Some("1".to_string()),
                signed_in: true,
            })
        }

        async fn open(&self, open: OpenConversation) -> Result<BackendConversationId, PortError> {
            let mut opens = self.opens.lock().unwrap();
            let refused =
                open.resume_session.is_some() && self.refuse_resume_on_open.load(Ordering::SeqCst);
            opens.push(open);
            if refused {
                return Err(PortError::not_found("no rollout found for thread id"));
            }
            Ok(BackendConversationId(format!("scripted-{}", opens.len())))
        }

        async fn start_turn(
            &self,
            _conversation: &BackendConversationId,
            input: TurnInput,
        ) -> Result<Stream<'static, BackendEvent>, PortError> {
            if self.running.load(Ordering::SeqCst) {
                return Err(PortError::refused("a turn is already running"));
            }
            self.inputs.lock().unwrap().push(input.text);
            if self.end_after_interrupt.load(Ordering::SeqCst) {
                self.running.store(true, Ordering::SeqCst);
                let interrupted = self.interrupted.clone();
                let running = self.running.clone();
                let end = futures::stream::once(async move {
                    interrupted.notified().await;
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    running.store(false, Ordering::SeqCst);
                    BackendEvent::TurnEnded {
                        reason: TurnEndReason::Interrupted,
                    }
                });
                let spoken = vec![
                    BackendEvent::TurnStarted,
                    BackendEvent::Text("Let me think.".to_string()),
                ];
                return Ok(boxed(futures::stream::iter(spoken).chain(end)));
            }
            if self.hang.load(Ordering::SeqCst) {
                return Ok(boxed(futures::stream::pending()));
            }
            let refusing = self.call_then_refuse_resume.lock().unwrap().clone();
            let resumed_access = self
                .opens
                .lock()
                .unwrap()
                .last()
                .and_then(|open| open.resume_session.as_ref().and(open.tool_server.clone()));
            if let (Some(tool_name), Some(access)) = (refusing, resumed_access) {
                reqwest::Client::new()
                    .post(&access.url)
                    .bearer_auth(&access.conversation_key)
                    .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                        "params": { "name": tool_name, "arguments": {} } }))
                    .send()
                    .await
                    .unwrap();
                return Err(PortError::not_found(
                    "no conversation found with this session id",
                ));
            }
            let turn = self.turns.lock().unwrap().pop_front().unwrap_or_default();
            Ok(boxed(futures::stream::iter(turn)))
        }

        async fn add_to_turn(
            &self,
            _conversation: &BackendConversationId,
            _text: String,
        ) -> Result<(), PortError> {
            Err(PortError::refused("not scripted"))
        }

        async fn interrupt(&self, _conversation: &BackendConversationId) -> Result<(), PortError> {
            self.interrupted.notify_one();
            Ok(())
        }

        async fn throw_away(
            &self,
            _conversation: &BackendConversationId,
            _mark: TurnMark,
        ) -> Result<(), PortError> {
            Err(PortError::refused("not scripted"))
        }

        async fn copy(
            &self,
            _conversation: &BackendConversationId,
            _tool_server: Option<ToolServerAccess>,
        ) -> Result<BackendConversationId, PortError> {
            Err(PortError::refused("not scripted"))
        }

        async fn answer(
            &self,
            _conversation: &BackendConversationId,
            _question: BackendQuestionId,
            _answer: String,
        ) -> Result<Stream<'static, BackendEvent>, PortError> {
            Err(PortError::refused("not scripted"))
        }

        async fn close(&self, _conversation: &BackendConversationId) {
            if self.slow_close.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            self.closed.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct OneBackend(Arc<ScriptedBackend>);

    impl BackendSource for OneBackend {
        fn backend(
            &self,
            _tool: VendorToolName,
        ) -> Result<Arc<dyn ConversationBackend>, PortError> {
            Ok(self.0.clone())
        }
    }

    /// Collects what a turn sends.
    #[derive(Default)]
    struct Collect(Mutex<Vec<Envelope>>);

    impl ReplySink for Collect {
        fn send(&self, envelope: Envelope) {
            self.0.lock().unwrap().push(envelope);
        }
    }

    impl Collect {
        /// The assistant's text pieces, with whether each is the last.
        fn assistant_text(&self) -> Vec<(String, bool)> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .filter_map(|envelope| envelope.decode::<VoiceText>())
                .map(Result::unwrap)
                .filter(|text| text.from == Speaker::Assistant)
                .map(|text| (text.append, text.done))
                .collect()
        }
    }

    struct Setup {
        _folder: tempfile::TempDir,
        database: Database,
        clock: Arc<dyn Clock>,
        vault_path: std::path::PathBuf,
        assistant: Assistant,
        backend: Arc<ScriptedBackend>,
        tool_server: Arc<ToolServer>,
    }

    async fn setup() -> Setup {
        let folder = tempfile::tempdir().unwrap();
        let database = Database::open(folder.path().join("test.db")).unwrap();
        let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1)));
        let assistants = AssistantStore::new(database.clone(), clock.clone());
        let assistant = assistants
            .create(NewAssistant::default_household(
                "Heem",
                "claude_code",
                "sonnet",
            ))
            .unwrap();
        let gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
        let tool_server = Arc::new(ToolServer::start(Arc::new(gateway)).await.unwrap());
        Setup {
            vault_path: folder.path().join("vault.json"),
            _folder: folder,
            database,
            clock,
            assistant,
            backend: Arc::new(ScriptedBackend::default()),
            tool_server,
        }
    }

    impl Setup {
        /// The conversations as a freshly started server has them: nothing
        /// open in memory, only what the tables hold.
        fn start_server(&self) -> Conversations {
            let conversations = Conversations::new(
                self.database.clone(),
                self.clock.clone(),
                Arc::new(AssistantStore::new(
                    self.database.clone(),
                    self.clock.clone(),
                )),
                AiProviders::new(Vault::open(&self.vault_path).unwrap()),
                Arc::new(Gateway::new(Arc::new(FakePermissionCheck::allow_all()))),
            );
            conversations.set_vendor_turns(Arc::new(ServerVendorTurns::with_backends(
                Arc::new(OneBackend(self.backend.clone())),
                self.database.clone(),
                self.clock.clone(),
                self.tool_server.clone(),
            )));
            conversations
        }

        async fn type_text(&self, conversations: &Conversations, text: &str) -> Arc<Collect> {
            let sink = Arc::new(Collect::default());
            conversations
                .typed(
                    TurnOrigin {
                        actor: Actor {
                            device: DeviceId("device-1".to_string()),
                            person: Some(PersonId("person-1".to_string())),
                            role: Some(Role::Admin),
                        },
                        capabilities: Capabilities::default(),
                        speaker_is_known: true,
                    },
                    Typed {
                        assistant: self.assistant.id.clone(),
                        text: text.to_string(),
                        about_email: None,
                        conversation: None,
                    },
                    sink.clone(),
                )
                .await;
            sink
        }

        /// The one conversation's id.
        fn conversation_id(&self) -> String {
            self.database
                .with(|connection| {
                    connection.query_row("SELECT conversation_id FROM conversations", [], |row| {
                        row.get(0)
                    })
                })
                .unwrap()
        }

        /// The stored entries, as (role, text).
        fn entries(&self) -> Vec<(String, String)> {
            self.database
                .with(|connection| {
                    let mut statement = connection.prepare(
                        "SELECT role, entry_text FROM conversation_entries ORDER BY entry_number",
                    )?;
                    statement
                        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                        .collect()
                })
                .unwrap()
        }
    }

    fn first_turn() -> Vec<BackendEvent> {
        vec![
            BackendEvent::TurnStarted,
            BackendEvent::Text("Adding milk.".to_string()),
            BackendEvent::ToolCallStarted {
                call_id: "call-1".to_string(),
                tool_name: "mcp__heem__lists__add_item".to_string(),
            },
            BackendEvent::ToolCallDone {
                call_id: "call-1".to_string(),
            },
            BackendEvent::SessionId("session-1".to_string()),
            BackendEvent::Text(" Done.".to_string()),
            BackendEvent::TurnEnded {
                reason: TurnEndReason::Done,
            },
        ]
    }

    fn answer(words: &str) -> Vec<BackendEvent> {
        vec![
            BackendEvent::TurnStarted,
            BackendEvent::Text(words.to_string()),
            BackendEvent::TurnEnded {
                reason: TurnEndReason::Done,
            },
        ]
    }

    #[tokio::test]
    async fn a_vendor_turn_streams_saves_keeps_the_session_and_resumes_it_after_a_restart() {
        let setup = setup().await;
        setup.backend.script(first_turn());
        let conversations = setup.start_server();
        let sink = setup
            .type_text(&conversations, "Put milk on the list")
            .await;

        assert_eq!(
            sink.assistant_text(),
            vec![
                ("Adding milk.".to_string(), false),
                (" Done.".to_string(), true)
            ]
        );
        assert_eq!(
            setup.entries(),
            vec![
                ("user".to_string(), "Put milk on the list".to_string()),
                ("assistant".to_string(), "Adding milk. Done.".to_string()),
            ]
        );
        let conversation_id = setup.conversation_id();
        let sessions = VendorSessionStore::new(setup.database.clone(), setup.clock.clone());
        assert_eq!(
            sessions
                .get(&conversation_id, VendorToolName::ClaudeCode)
                .unwrap(),
            Some("session-1".to_string())
        );
        {
            let opens = setup.backend.opens.lock().unwrap();
            assert_eq!(opens[0].resume_session, None);
            assert_eq!(opens[0].model_name, "sonnet");
            assert!(opens[0].tool_server.is_some());
        }

        // After a restart the conversation is opened again and resumes the session.
        setup.backend.script(answer("You asked for milk."));
        let conversations = setup.start_server();
        setup.type_text(&conversations, "What did I ask?").await;
        let opens = setup.backend.opens.lock().unwrap();
        assert_eq!(opens.len(), 2);
        assert_eq!(opens[1].resume_session, Some("session-1".to_string()));
        // The vendor keeps the history: only the new line is sent.
        assert_eq!(setup.backend.inputs.lock().unwrap()[1], "What did I ask?");
    }

    #[tokio::test]
    async fn without_a_session_the_first_input_starts_with_the_transcript() {
        let setup = setup().await;
        setup.backend.script(first_turn());
        let conversations = setup.start_server();
        setup
            .type_text(&conversations, "Put milk on the list")
            .await;
        setup
            .database
            .with(|connection| connection.execute("DELETE FROM vendor_conversation_sessions", []))
            .unwrap();

        setup.backend.script(answer("You asked for milk."));
        let conversations = setup.start_server();
        setup.type_text(&conversations, "What did I ask?").await;
        assert_eq!(setup.backend.opens.lock().unwrap()[1].resume_session, None);
        let input = setup.backend.inputs.lock().unwrap()[1].clone();
        assert!(
            input.contains("Person: Put milk on the list\n\nAssistant: Adding milk. Done."),
            "{input}"
        );
        assert!(input.ends_with("What did I ask?"), "{input}");
    }

    /// Records what a watcher of tool calls is told.
    #[derive(Default)]
    struct RecordingWatcher(Mutex<Vec<String>>);

    impl ToolInputWatcher for RecordingWatcher {
        fn turn_started(&self, turn: WatchedTurn) {
            let started = format!("started {}", turn.conversation_id);
            self.0.lock().unwrap().push(started);
        }
        fn step_started(&self, _turn_id: &str) {}
        fn turn_read_outside(&self, _turn_id: &str) {}
        fn conversation_read_outside(&self, _conversation_id: &str) {}
        fn piece(&self, _turn_id: &str, _call_index: u32, _tool_name: &str, _piece: &str) {}
        fn call_failed(&self, _turn_id: &str, _tool_name: &str) {}
        fn turn_ended(&self, _turn_id: &str) {
            self.0.lock().unwrap().push("ended".to_string());
        }
    }

    // `screen.show` finds its conversation through the watcher.
    #[tokio::test]
    async fn a_vendor_turn_is_known_to_the_watcher_of_tool_calls() {
        let setup = setup().await;
        setup.backend.script(answer("Hello."));
        let conversations = setup.start_server();
        let watcher = Arc::new(RecordingWatcher::default());
        conversations.set_tool_input_watcher(watcher.clone());
        setup.type_text(&conversations, "Hi").await;

        let started = format!("started {}", setup.conversation_id());
        assert_eq!(
            *watcher.0.lock().unwrap(),
            vec![started, "ended".to_string()]
        );
    }

    #[tokio::test]
    async fn a_failed_vendor_turn_says_the_failure_sentence() {
        let setup = setup().await;
        setup.backend.script(vec![
            BackendEvent::TurnStarted,
            BackendEvent::TurnEnded {
                reason: TurnEndReason::Failed("not signed in".to_string()),
            },
        ]);
        let conversations = setup.start_server();
        let sink = setup.type_text(&conversations, "Hi").await;
        assert_eq!(
            sink.assistant_text(),
            vec![(FAILED_SENTENCE.to_string(), true)]
        );
        assert_eq!(
            setup.entries().last(),
            Some(&("assistant".to_string(), FAILED_SENTENCE.to_string()))
        );
    }

    fn list_tool() -> ToolSpec {
        ToolSpec {
            name: "lists.add_item".to_string(),
            module: "lists".to_string(),
            description: "Add an item.".to_string(),
            parameters: json!({ "type": "object", "properties": {} }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    /// The start of a vendor turn of the conversation.
    fn vendor_start(conversation_id: &str, tools: Vec<ToolSpec>) -> VendorTurnStart {
        VendorTurnStart {
            conversation_id: conversation_id.to_string(),
            provider_name: "claude_code".to_string(),
            model_name: "sonnet".to_string(),
            prompt: "You are Heem.".to_string(),
            caller: Caller {
                actor: Actor {
                    device: DeviceId("device-1".to_string()),
                    person: Some(PersonId("person-1".to_string())),
                    role: Some(Role::Member),
                },
                assistant: AssistantId("assistant-1".to_string()),
                assistant_modules: AssistantModules::Named(BTreeSet::from(["lists".to_string()])),
                guest_assistant: false,
                capabilities: Default::default(),
                speaker_is_known: true,
                turn_read_outside: false,
            },
            tools,
            input_text: "Put milk on the list".to_string(),
            earlier_transcript: String::new(),
            earlier_saved_until: None,
        }
    }

    #[tokio::test]
    async fn a_turn_right_after_a_cancelled_one_waits_for_its_end() {
        let setup = setup().await;
        setup
            .backend
            .end_after_interrupt
            .store(true, Ordering::SeqCst);
        let turns = ServerVendorTurns::with_backends(
            Arc::new(OneBackend(setup.backend.clone())),
            setup.database.clone(),
            setup.clock.clone(),
            setup.tool_server.clone(),
        );
        let cancelled = turns
            .start_turn(vendor_start("conversation-1", Vec::new()))
            .await
            .unwrap();
        // The person cancels; the backend reports the interruption later.
        drop(cancelled);

        setup
            .backend
            .end_after_interrupt
            .store(false, Ordering::SeqCst);
        setup.backend.script(answer("Hello."));
        let next = turns
            .start_turn(vendor_start("conversation-1", Vec::new()))
            .await;
        assert!(next.is_ok(), "{:?}", next.err());
        assert_eq!(setup.backend.inputs.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn shutdown_waits_for_a_cancelled_turns_close() {
        let setup = setup().await;
        setup
            .backend
            .end_after_interrupt
            .store(true, Ordering::SeqCst);
        setup.backend.slow_close.store(true, Ordering::SeqCst);
        let turns = ServerVendorTurns::with_backends(
            Arc::new(OneBackend(setup.backend.clone())),
            setup.database.clone(),
            setup.clock.clone(),
            setup.tool_server.clone(),
        );
        let cancelled = turns
            .start_turn(vendor_start("conversation-1", Vec::new()))
            .await
            .unwrap();
        // The clean-up takes the conversation out of the list and is still
        // closing it when the server shuts down.
        drop(cancelled);
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(setup.backend.closed.load(Ordering::SeqCst), 0);
        turns.close_all().await;
        assert_eq!(setup.backend.closed.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_idle_sweep_never_closes_a_conversation_whose_turn_runs() {
        let setup = setup().await;
        setup
            .backend
            .end_after_interrupt
            .store(true, Ordering::SeqCst);
        let clock = Arc::new(FakeClock::new(Timestamp(1)));
        let turns = ServerVendorTurns::with_backends(
            Arc::new(OneBackend(setup.backend.clone())),
            setup.database.clone(),
            clock.clone(),
            setup.tool_server.clone(),
        );
        let running = turns
            .start_turn(vendor_start("conversation-1", Vec::new()))
            .await
            .unwrap();

        // Past the idle time, another conversation starts while the first
        // one's turn still runs.
        clock.advance(11 * 60 * 1000);
        setup
            .backend
            .end_after_interrupt
            .store(false, Ordering::SeqCst);
        setup.backend.running.store(false, Ordering::SeqCst);
        setup.backend.script(answer("Hello."));
        let _other = turns
            .start_turn(vendor_start("conversation-2", Vec::new()))
            .await
            .unwrap();
        assert_eq!(setup.tool_server.open_keys(), 2);
        drop(running);
    }

    #[tokio::test]
    async fn a_conversation_that_went_on_without_the_session_starts_again_with_the_transcript() {
        let setup = setup().await;
        setup.backend.script(first_turn());
        let conversations = setup.start_server();
        setup
            .type_text(&conversations, "Put milk on the list")
            .await;
        let conversation_id = setup.conversation_id();

        // The assistant ran on another provider for a turn, saved later than
        // the session's last turn.
        setup
            .database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO conversation_entries (conversation_id, entry_number, role, \
                     entry_text, device_id, was_typed, created_at) VALUES \
                     (?1, 3, 'user', 'Say hi', 'device-1', 1, 2), \
                     (?1, 4, 'assistant', 'Hi from another provider.', 'device-1', 1, 2)",
                    [&conversation_id],
                )
            })
            .unwrap();

        // Back on Claude Code, with its conversation still open.
        setup.backend.script(answer("You asked for milk."));
        setup.type_text(&conversations, "What did I ask?").await;
        let opens = setup.backend.opens.lock().unwrap();
        assert_eq!(opens.len(), 2);
        assert_eq!(opens[1].resume_session, None);
        let input = setup.backend.inputs.lock().unwrap()[1].clone();
        assert!(
            input.contains("Person: Say hi\n\nAssistant: Hi from another provider."),
            "{input}"
        );
        assert!(input.ends_with("What did I ask?"), "{input}");
    }

    #[tokio::test]
    async fn a_turn_dropped_before_its_first_event_leaves_no_open_key() {
        let setup = setup().await;
        setup.backend.hang.store(true, Ordering::SeqCst);
        let turns = ServerVendorTurns::with_backends(
            Arc::new(OneBackend(setup.backend.clone())),
            setup.database.clone(),
            setup.clock.clone(),
            setup.tool_server.clone(),
        );
        let dropped = tokio::time::timeout(
            Duration::from_millis(100),
            turns.start_turn(vendor_start("conversation-1", Vec::new())),
        )
        .await;
        assert!(
            dropped.is_err(),
            "the turn gave no event, so it never began"
        );
        assert_eq!(setup.backend.opens.lock().unwrap().len(), 1);
        assert_eq!(setup.tool_server.open_keys(), 0);
    }

    #[tokio::test]
    async fn a_codex_turn_stores_its_thread_and_starts_anew_when_the_resume_is_refused() {
        let setup = setup().await;
        let codex_start = || VendorTurnStart {
            provider_name: "codex".to_string(),
            model_name: "gpt-6.2-sol".to_string(),
            earlier_transcript: "Person: Hi\n\nAssistant: Hello.".to_string(),
            ..vendor_start("conversation-1", Vec::new())
        };
        let start_server = || {
            ServerVendorTurns::with_backends(
                Arc::new(OneBackend(setup.backend.clone())),
                setup.database.clone(),
                setup.clock.clone(),
                setup.tool_server.clone(),
            )
        };
        let sessions = VendorSessionStore::new(setup.database.clone(), setup.clock.clone());
        setup
            .database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO conversations (conversation_id, assistant_id, started_at, \
                     last_active_at) VALUES ('conversation-1', ?1, 1, 1)",
                    [&setup.assistant.id.0],
                )
            })
            .unwrap();

        setup.backend.script(first_turn());
        let turn = start_server().start_turn(codex_start()).await.unwrap();
        turn.events.collect::<Vec<_>>().await;
        drop(turn.interrupt_on_drop);
        assert_eq!(
            sessions
                .get("conversation-1", VendorToolName::Codex)
                .unwrap(),
            Some("session-1".to_string())
        );

        // After a restart Codex has no record of the thread: a new one starts
        // with the transcript.
        setup
            .backend
            .refuse_resume_on_open
            .store(true, Ordering::SeqCst);
        setup.backend.script(answer("Hello again."));
        let turn = start_server().start_turn(codex_start()).await.unwrap();
        turn.events.collect::<Vec<_>>().await;
        let opens = setup.backend.opens.lock().unwrap();
        assert_eq!(opens.len(), 3);
        assert_eq!(opens[1].resume_session, Some("session-1".to_string()));
        assert_eq!(opens[2].resume_session, None);
        let input = setup.backend.inputs.lock().unwrap()[1].clone();
        assert!(input.starts_with("What was said"), "{input}");
        assert_eq!(setup.tool_server.open_keys(), 1);
    }

    #[tokio::test]
    async fn a_resume_refused_after_a_tool_call_ran_is_not_started_again() {
        let setup = setup().await;
        // The first turn stores the session `session-1`.
        setup.backend.script(first_turn());
        let conversations = setup.start_server();
        setup
            .type_text(&conversations, "Put milk on the list")
            .await;
        let conversation_id = setup.conversation_id();

        // After a restart, resuming it: a tool call runs, then the backend
        // refuses the session.
        let tool = Arc::new(FakeTool::new(list_tool(), Ok(json!({ "ok": true }))));
        let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
        gateway.register(tool.clone() as Arc<dyn Tool>);
        let tool_server = Arc::new(ToolServer::start(Arc::new(gateway)).await.unwrap());
        let turns = ServerVendorTurns::with_backends(
            Arc::new(OneBackend(setup.backend.clone())),
            setup.database.clone(),
            setup.clock.clone(),
            tool_server.clone(),
        );
        *setup.backend.call_then_refuse_resume.lock().unwrap() =
            Some("lists__add_item".to_string());
        setup.backend.script(answer("Added."));

        let failed = turns
            .start_turn(vendor_start(&conversation_id, vec![list_tool()]))
            .await;
        assert!(failed.is_err());
        // The call ran once, and the turn was not started again without the session.
        assert_eq!(tool.calls().len(), 1);
        let opens = setup.backend.opens.lock().unwrap();
        assert_eq!(opens.len(), 2);
        assert_eq!(opens[1].resume_session, Some("session-1".to_string()));
        assert_eq!(tool_server.open_keys(), 0);
    }
}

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

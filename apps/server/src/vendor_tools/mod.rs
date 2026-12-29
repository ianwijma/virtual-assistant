//! The vendors' AI tools (Claude Code and Codex): installing and updating the
//! vendor's release, and the sign-in through the tool's own sign-in. Only an
//! admin may use them. `connection` hands every `vendor_tools.*` message to
//! [`VendorTools::handle`].
//!
//! What must survive a restart, which tool is installed at which version, is
//! in the table `vendor_tool_installs`. An install or a sign-in in progress is
//! kept in memory only and is forgotten on a restart: the tool then shows as
//! installed or not installed from the table, and a sign-in has to be started
//! again. The tool keeps its own credential in its own home folder, which the
//! server never reads.
//!
//! An assistant whose provider is one of the tools has its turns run by
//! [`turns::ServerVendorTurns`], which keeps each conversation's vendor session
//! in the table `vendor_conversation_sessions`.

pub mod install;
pub mod releases;
pub mod sessions;
pub mod sign_in;
pub mod store;
#[cfg(test)]
mod tests;
pub mod tool_server;
pub mod turns;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::usage_limits::UsageLimit;
use heem_protocol::vendor_tools::{
    InstallStage, SignInStage, SignInWarning, VendorToolInstall, VendorToolName, VendorToolRefused,
    VendorToolSignIn, VendorToolSignInCancel, VendorToolSignInCode, VendorToolState,
    VendorToolStateChanged, VendorToolUpdate, VendorToolsList, VendorToolsStates,
};
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use self::install::{ReleaseSource, install_release};
use self::releases::{Release, fixed_version, home_folder, tool_folder};
use self::sign_in::{PromptReader, SignInProcess, is_signed_in};
use self::store::{InstallStore, InstalledTool};
use crate::connection::{ConnectionId, Registry};
use crate::db::Database;

/// How long a sign-in waits for the person. Codex's one-time code runs out
/// after 15 minutes.
const SIGN_IN_TIME_LIMIT: Duration = Duration::from_secs(15 * 60);

/// What the server tells a running sign-in task.
enum SignInCommand {
    /// The code the person pasted.
    Code(String),
    Cancel,
}

/// A sign-in in progress.
#[derive(Clone)]
struct SignInSession {
    sign_in_attempt_id: String,
    commands: UnboundedSender<SignInCommand>,
}

/// What a tool does at the moment. Memory only, forgotten on a restart.
#[derive(Clone)]
struct Live {
    /// The install or update in progress, or why the last one failed.
    install: Option<InstallStage>,
    sign_in: SignInStage,
    session: Option<SignInSession>,
}

impl Live {
    fn new() -> Self {
        Self {
            install: None,
            sign_in: SignInStage::Unknown,
            session: None,
        }
    }
}

fn index(tool: VendorToolName) -> usize {
    match tool {
        VendorToolName::ClaudeCode => 0,
        VendorToolName::Codex => 1,
    }
}

/// How a tool stands, from its installed row and its live state.
fn state_from(
    tool: VendorToolName,
    installed: Option<InstalledTool>,
    live: &Live,
) -> VendorToolState {
    let install = live.install.clone().unwrap_or(if installed.is_some() {
        InstallStage::Installed
    } else {
        InstallStage::NotInstalled
    });
    let sign_in = if installed.is_some() {
        live.sign_in.clone()
    } else {
        SignInStage::Unknown
    };
    VendorToolState {
        tool_name: tool,
        sign_in_warning: Some(sign_in_warning(tool)),
        fixed_version: fixed_version(tool).to_string(),
        installed_version: installed.map(|installed| installed.installed_version),
        install,
        sign_in,
    }
}

const TOOLS: [VendorToolName; 2] = [VendorToolName::ClaudeCode, VendorToolName::Codex];

/// The warning the admin page states at the sign-in. The words are the ones the
/// design records: Anthropic's terms for Claude (AI providers, admin panel) and
/// Codex's own documentation (harness research).
fn sign_in_warning(tool: VendorToolName) -> SignInWarning {
    match tool {
        VendorToolName::ClaudeCode => SignInWarning {
            warning_text: "Shared household use of a Claude subscription can lead to the vendor \
                           closing the account. Anthropic's terms do not allow another \
                           application to offer the sign-in of a Claude plan or to send requests \
                           through it."
                .to_string(),
            documentation_link: Some(
                "https://code.claude.com/docs/en/legal-and-compliance#authentication-and-credential-use"
                    .to_string(),
            ),
        },
        VendorToolName::Codex => SignInWarning {
            warning_text: "Codex's documentation says sign-in through the app-server \"has never \
                           been permitted for commercial or hosted services\". Shared household \
                           use can also lead to the vendor closing the account."
                .to_string(),
            // No link for now (decision 1814): a link comes when OpenAI's page is confirmed.
            documentation_link: None,
        },
    }
}

/// The handlers of the `vendor_tools.*` messages.
pub struct VendorTools {
    store: InstallStore,
    registry: Arc<Registry>,
    clock: Arc<dyn Clock>,
    source: Arc<dyn ReleaseSource>,
    data_dir: PathBuf,
    ids: Mutex<MessageIds>,
    live: Mutex<[Live; 2]>,
}

impl VendorTools {
    /// The handlers over the server's data folder. `source` is where releases
    /// come from: [`install::HttpReleaseSource`] in the server.
    pub fn new(
        database: Database,
        registry: Arc<Registry>,
        clock: Arc<dyn Clock>,
        source: Arc<dyn ReleaseSource>,
        data_dir: PathBuf,
    ) -> Self {
        Self {
            store: InstallStore::new(database),
            registry,
            clock,
            source,
            data_dir,
            ids: Mutex::new(MessageIds::new()),
            live: Mutex::new([Live::new(), Live::new()]),
        }
    }

    /// Handle a `vendor_tools.*` message. `false` means it is not one. This is
    /// the entry point `connection` calls. `connection` is the connection the
    /// message came in on: the replies and the state changes go to it alone.
    pub async fn handle(
        self: &Arc<Self>,
        actor: &Actor,
        connection: ConnectionId,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "vendor_tools.list" => {
                if self
                    .admin_message::<VendorToolsList>(actor, connection, envelope)
                    .is_none()
                {
                    return Ok(true);
                }
                for tool in TOOLS {
                    self.refresh_sign_in(tool).await?;
                }
                let tools = TOOLS
                    .into_iter()
                    .map(|tool| self.state(tool))
                    .collect::<Result<Vec<_>, _>>()?;
                self.reply(connection, re, &VendorToolsStates { tools });
            }
            "vendor_tools.install" => {
                let Some(message) =
                    self.admin_message::<VendorToolInstall>(actor, connection, envelope)
                else {
                    return Ok(true);
                };
                self.start_install(connection, re, message.tool_name, false)
                    .await?;
            }
            "vendor_tools.update" => {
                let Some(message) =
                    self.admin_message::<VendorToolUpdate>(actor, connection, envelope)
                else {
                    return Ok(true);
                };
                self.start_install(connection, re, message.tool_name, true)
                    .await?;
            }
            "vendor_tools.sign_in" => {
                let Some(message) =
                    self.admin_message::<VendorToolSignIn>(actor, connection, envelope)
                else {
                    return Ok(true);
                };
                self.start_sign_in(connection, re, message.tool_name)
                    .await?;
            }
            "vendor_tools.sign_in_code" => {
                let Some(message) =
                    self.admin_message::<VendorToolSignInCode>(actor, connection, envelope)
                else {
                    return Ok(true);
                };
                self.answer_current_sign_in(
                    connection,
                    re,
                    message.tool_name,
                    &message.sign_in_attempt_id,
                    Some(message.pasted_code),
                )?;
            }
            "vendor_tools.sign_in_cancel" => {
                let Some(message) =
                    self.admin_message::<VendorToolSignInCancel>(actor, connection, envelope)
                else {
                    return Ok(true);
                };
                self.answer_current_sign_in(
                    connection,
                    re,
                    message.tool_name,
                    &message.sign_in_attempt_id,
                    None,
                )?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// How much of the plan of a tool is used, as the tool tells it. None when nobody
    /// is signed in to it. No message goes to a model.
    pub async fn plan_usage(
        &self,
        tool: VendorToolName,
    ) -> Option<Result<Vec<UsageLimit>, PortError>> {
        match self.check(tool).await {
            Ok(state) if state.sign_in == SignInStage::SignedIn => {}
            Ok(_) => return None,
            Err(error) => return Some(Err(error)),
        }
        let program = match self.store.installed(tool) {
            Ok(installed) => PathBuf::from(installed?.binary_path),
            Err(error) => return Some(Err(error)),
        };
        let home = home_folder(&self.data_dir, tool);
        Some(match tool {
            VendorToolName::ClaudeCode => {
                heem_ai::cli::claude_code::plan_usage(&program, &home).await
            }
            VendorToolName::Codex => heem_ai::cli::codex::plan_usage(&program, &home).await,
        })
    }

    /// The state of a tool, as the admin panel shows it. The live lock is taken
    /// before the row is read, as in `begin_install`, so a finishing install
    /// cannot clear its busy mark between the two reads.
    pub fn state(&self, tool: VendorToolName) -> Result<VendorToolState, PortError> {
        let live = self.live.lock().unwrap();
        let installed = self.store.installed(tool)?;
        Ok(state_from(tool, installed, &live[index(tool)]))
    }

    /// The tool's own check: whether it is installed, and when it is, ask it
    /// whether someone is signed in. The AI providers page uses it as the
    /// state and the test of Claude Code and Codex.
    pub async fn check(&self, tool: VendorToolName) -> Result<VendorToolState, PortError> {
        self.refresh_sign_in(tool).await?;
        self.state(tool)
    }

    async fn start_install(
        self: &Arc<Self>,
        connection: ConnectionId,
        re: MessageId,
        tool: VendorToolName,
        update: bool,
    ) -> Result<(), PortError> {
        // Nothing that can fail sits between marking the tool busy and
        // spawning the worker: the first reply is built from the row that
        // `begin_install` read.
        let (release, state) = match self.begin_install(tool, update) {
            Ok(started) => started,
            Err(reason) => {
                self.refuse(connection, re, tool, reason);
                return Ok(());
            }
        };
        self.reply(connection, re, &VendorToolStateChanged { state });
        let this = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(error) = this.finish_install(tool, release, connection).await {
                tracing::warn!("install of {tool:?}: {error:?}");
            }
        });
        Ok(())
    }

    /// Check that the install or update may start, and mark it as started. The
    /// error is a reason in words for the admin. The lock on the live state is
    /// held from the read of the installed row to the mark, so a running install
    /// that has just recorded its row cannot be missed: it clears its mark only
    /// after the row is written, and that needs this lock. Returns the release
    /// and the state to tell the admin first.
    fn begin_install(
        &self,
        tool: VendorToolName,
        update: bool,
    ) -> Result<(Release, VendorToolState), String> {
        let mut live = self.live.lock().unwrap();
        let installed = self
            .store
            .installed(tool)
            .map_err(|error| format!("the install state could not be read: {error:?}"))?;
        match (&installed, update) {
            (None, true) => return Err("It is not installed. Install it first.".to_string()),
            (Some(installed), true) if installed.installed_version == fixed_version(tool) => {
                return Err("It is already at the fixed version.".to_string());
            }
            (Some(_), false) => {
                return Err("It is already installed. Update it instead.".to_string());
            }
            _ => {}
        }
        let release = self
            .source
            .release(tool)
            .ok_or_else(|| "This platform is not supported.".to_string())?;
        let live = &mut live[index(tool)];
        if matches!(live.install, Some(InstallStage::Downloading { .. })) {
            return Err("An install is already running.".to_string());
        }
        if live.session.is_some() {
            return Err("A sign-in is running. Wait for it or cancel it first.".to_string());
        }
        live.install = Some(InstallStage::Downloading { percent: 0 });
        Ok((release, state_from(tool, installed, live)))
    }

    /// Download, check and place the release, and say how it went.
    async fn finish_install(
        &self,
        tool: VendorToolName,
        release: Release,
        connection: ConnectionId,
    ) -> Result<(), PortError> {
        let folder = tool_folder(&self.data_dir, tool);
        if let Err(error) = self.prepare_home(tool) {
            tracing::warn!("home folder of {tool:?} could not be made: {error}");
        }
        let last_percent = AtomicU8::new(0);
        let on_progress = |percent: u8| {
            if last_percent.swap(percent, Ordering::Relaxed) != percent {
                self.live.lock().unwrap()[index(tool)].install =
                    Some(InstallStage::Downloading { percent });
                self.push(connection, tool);
            }
        };
        let result =
            install_release(self.source.as_ref(), tool, &release, &folder, &on_progress).await;
        // Whatever goes wrong, the tool ends in `Failed`, not `Downloading`, so
        // the admin can try again. The earlier install stays as it was: it lives
        // in the folder of its own version and its row is only replaced on success.
        let outcome = match result {
            Ok(placed) => {
                let recorded = self.store.record(
                    tool,
                    &InstalledTool {
                        installed_version: release.version.clone(),
                        binary_path: placed.binary_path.to_string_lossy().into_owned(),
                        download_sha256: placed.download_sha256,
                        installed_at: self.clock.now().0,
                    },
                );
                match recorded {
                    Ok(()) => {
                        remove_older_versions(&folder, &release.version);
                        None
                    }
                    Err(error) => {
                        tracing::warn!("install of {tool:?} could not be recorded: {error:?}");
                        let _ = std::fs::remove_dir_all(folder.join(&release.version));
                        Some("the install could not be saved in the database".to_string())
                    }
                }
            }
            Err(reason) => Some(reason),
        };
        self.live.lock().unwrap()[index(tool)].install =
            outcome.map(|reason| InstallStage::Failed { reason });
        self.push(connection, tool);
        // The new program tells whether someone is signed in already.
        if let Err(error) = self.refresh_sign_in(tool).await {
            tracing::warn!("sign-in check of {tool:?}: {error:?}");
        }
        self.push(connection, tool);
        Ok(())
    }

    /// Make the tool's home folder, private (0700), before anything runs the
    /// tool with it. A tool that makes the folder itself uses the umask, which
    /// can leave others able to write it. Called before every install, status
    /// check and sign-in.
    fn prepare_home(&self, tool: VendorToolName) -> std::io::Result<std::path::PathBuf> {
        let home = home_folder(&self.data_dir, tool);
        crate::files::create_private_dir(&home)?;
        Ok(home)
    }

    /// Ask an installed tool whether someone is signed in, unless a sign-in is
    /// waiting.
    async fn refresh_sign_in(&self, tool: VendorToolName) -> Result<(), PortError> {
        let Some(installed) = self.store.installed(tool)? else {
            return Ok(());
        };
        if self.live.lock().unwrap()[index(tool)].session.is_some() {
            return Ok(());
        }
        let home = match self.prepare_home(tool) {
            Ok(home) => home,
            Err(error) => {
                tracing::warn!("home folder of {tool:?} could not be made: {error}");
                return Ok(());
            }
        };
        let answer = is_signed_in(tool, std::path::Path::new(&installed.binary_path), &home).await;
        let mut live = self.live.lock().unwrap();
        let live = &mut live[index(tool)];
        if live.session.is_none() {
            live.sign_in = match answer {
                Some(true) => SignInStage::SignedIn,
                Some(false) => SignInStage::SignedOut,
                None => SignInStage::Unknown,
            };
        }
        Ok(())
    }

    async fn start_sign_in(
        self: &Arc<Self>,
        connection: ConnectionId,
        re: MessageId,
        tool: VendorToolName,
    ) -> Result<(), PortError> {
        let (commands, command_receiver) = unbounded_channel();
        let sign_in_attempt_id = new_attempt_id();
        // The lock is held from the read of the installed row to the start of
        // the process: two requests cannot both start one, and an update cannot
        // replace the program in between. The session is marked only once the
        // process runs, and the first reply is built from the row read here, so
        // nothing that can fail sits between the mark and the worker.
        let started = {
            let mut live = self.live.lock().unwrap();
            let live = &mut live[index(tool)];
            match self.store.installed(tool) {
                Err(error) => Err(format!("the install state could not be read: {error:?}")),
                Ok(None) => Err("It is not installed. Install it first.".to_string()),
                // An update that is finishing removes the old program, which
                // this sign-in would start.
                Ok(Some(_)) if matches!(live.install, Some(InstallStage::Downloading { .. })) => {
                    Err("An install or update is running. Wait for it to finish.".to_string())
                }
                Ok(Some(_)) if live.session.is_some() => {
                    Err("A sign-in is already waiting. Cancel it first.".to_string())
                }
                Ok(Some(installed)) => match self.prepare_home(tool) {
                    Err(error) => Err(format!("The tool's folder could not be made: {error}")),
                    Ok(home) => match SignInProcess::spawn(
                        tool,
                        std::path::Path::new(&installed.binary_path),
                        &home,
                    ) {
                        Ok(started) => {
                            live.session = Some(SignInSession {
                                sign_in_attempt_id: sign_in_attempt_id.clone(),
                                commands,
                            });
                            live.sign_in = SignInStage::Waiting {
                                sign_in_attempt_id: sign_in_attempt_id.clone(),
                                link: None,
                                user_code: None,
                                needs_pasted_code: false,
                            };
                            Ok((started, state_from(tool, Some(installed), live)))
                        }
                        Err(error) => {
                            Err(format!("The tool's sign-in could not be started: {error}"))
                        }
                    },
                },
            }
        };
        let ((process, lines), state) = match started {
            Ok(started) => started,
            Err(reason) => {
                self.refuse(connection, re, tool, reason);
                return Ok(());
            }
        };
        self.reply(connection, re, &VendorToolStateChanged { state });
        let this = Arc::clone(self);
        tokio::spawn(async move {
            this.run_sign_in(
                tool,
                sign_in_attempt_id,
                process,
                lines,
                command_receiver,
                connection,
            )
            .await;
        });
        Ok(())
    }

    /// Follow a sign-in until it ends.
    async fn run_sign_in(
        &self,
        tool: VendorToolName,
        sign_in_attempt_id: String,
        mut process: SignInProcess,
        mut lines: UnboundedReceiver<String>,
        mut commands: UnboundedReceiver<SignInCommand>,
        connection: ConnectionId,
    ) {
        let mut reader = PromptReader::new(tool);
        let mut lines_open = true;
        let time_limit = tokio::time::sleep(SIGN_IN_TIME_LIMIT);
        tokio::pin!(time_limit);
        let outcome = loop {
            tokio::select! {
                line = lines.recv(), if lines_open => match line {
                    Some(line) => {
                        if let Some(prompt) = reader.feed(&line) {
                            self.live.lock().unwrap()[index(tool)].sign_in = SignInStage::Waiting {
                                sign_in_attempt_id: sign_in_attempt_id.clone(),
                                link: Some(prompt.link),
                                user_code: prompt.user_code,
                                needs_pasted_code: prompt.needs_pasted_code,
                            };
                            self.push(connection, tool);
                        }
                    }
                    None => lines_open = false,
                },
                command = commands.recv() => match command {
                    Some(SignInCommand::Code(code)) => {
                        if process.send_code(&code).await.is_err() {
                            process.stop().await;
                            break Some(SignInStage::Failed {
                                reason: "The code could not be given to the tool.".to_string(),
                            });
                        }
                    }
                    Some(SignInCommand::Cancel) | None => {
                        process.stop().await;
                        break None;
                    }
                },
                ended_well = process.wait() => {
                    break Some(if ended_well {
                        SignInStage::SignedIn
                    } else {
                        SignInStage::Failed {
                            reason: "The tool ended the sign-in without signing in.".to_string(),
                        }
                    });
                }
                () = &mut time_limit => {
                    process.stop().await;
                    break Some(SignInStage::Failed {
                        reason: "The sign-in took too long and was stopped.".to_string(),
                    });
                }
            }
        };
        let failed = matches!(outcome, Some(SignInStage::Failed { .. }));
        {
            let mut live = self.live.lock().unwrap();
            let live = &mut live[index(tool)];
            live.session = None;
            live.sign_in = outcome.unwrap_or(SignInStage::Unknown);
        }
        // Unless it failed, the tool itself says whether someone is signed in.
        if !failed && let Err(error) = self.refresh_sign_in(tool).await {
            tracing::warn!("sign-in check of {tool:?}: {error:?}");
        }
        self.push(connection, tool);
    }

    /// A pasted code (`Some`) or a cancel (`None`) for a sign-in. Refused when
    /// the attempt is not the current one.
    fn answer_current_sign_in(
        &self,
        connection: ConnectionId,
        re: MessageId,
        tool: VendorToolName,
        sign_in_attempt_id: &str,
        pasted_code: Option<String>,
    ) -> Result<(), PortError> {
        let session = {
            let live = self.live.lock().unwrap();
            let live = &live[index(tool)];
            live.session
                .clone()
                .filter(|session| session.sign_in_attempt_id == sign_in_attempt_id)
                .map(|session| (session, live.sign_in.clone()))
        };
        let Some((session, sign_in)) = session else {
            self.refuse(
                connection,
                re,
                tool,
                "That sign-in is not the current one. Start it again.".to_string(),
            );
            return Ok(());
        };
        let command = match pasted_code {
            None => SignInCommand::Cancel,
            Some(code) => {
                let takes_code = matches!(
                    sign_in,
                    SignInStage::Waiting {
                        needs_pasted_code: true,
                        ..
                    }
                );
                if !takes_code || code.trim().is_empty() {
                    self.refuse(
                        connection,
                        re,
                        tool,
                        "This sign-in takes no pasted code now.".to_string(),
                    );
                    return Ok(());
                }
                SignInCommand::Code(code)
            }
        };
        if session.commands.send(command).is_err() {
            self.refuse(
                connection,
                re,
                tool,
                "That sign-in is not the current one. Start it again.".to_string(),
            );
            return Ok(());
        }
        self.reply(
            connection,
            re,
            &VendorToolStateChanged {
                state: self.state(tool)?,
            },
        );
        Ok(())
    }

    fn admin_message<M: Message>(
        &self,
        actor: &Actor,
        connection: ConnectionId,
        envelope: &Envelope,
    ) -> Option<M> {
        if actor.role != Some(Role::Admin) {
            self.reply(
                connection,
                envelope.id,
                &PermissionDenied {
                    reason: "only an admin may manage the vendors' tools".to_string(),
                },
            );
            return None;
        }
        match envelope.decode::<M>()? {
            Ok(message) => Some(message),
            Err(error) => {
                tracing::warn!("bad {}: {error}", envelope.kind);
                None
            }
        }
    }

    /// Answer a request on the connection it came in on.
    fn reply<M: Message>(&self, connection: ConnectionId, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_connection(connection, envelope);
        }
    }

    /// Tell the connection that started an install or sign-in how a tool
    /// stands now.
    fn push(&self, connection: ConnectionId, tool: VendorToolName) {
        let Ok(state) = self.state(tool) else {
            return;
        };
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::new(id, &VendorToolStateChanged { state }) {
            self.registry.send_to_connection(connection, envelope);
        }
    }

    fn refuse(
        &self,
        connection: ConnectionId,
        re: MessageId,
        tool: VendorToolName,
        reason: String,
    ) {
        self.reply(
            connection,
            re,
            &VendorToolRefused {
                tool_name: tool,
                reason,
            },
        );
    }
}

/// A name for one sign-in, which a pasted code or a cancel must carry.
fn new_attempt_id() -> String {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the system has a source of random numbers");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Remove the folders of other versions in the tool's folder. The home folder
/// stays. A folder that cannot be removed is left.
fn remove_older_versions(folder: &std::path::Path, keep_version: &str) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name != keep_version && name != "home" && entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

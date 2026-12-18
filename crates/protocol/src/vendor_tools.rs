//! The vendors' AI tools (Claude Code and Codex) as the admin panel manages
//! them: their state, installing or updating the vendor's release, and the
//! sign-in steps.
//!
//! Admin only; a member is refused. The server answers a request with the
//! tool's state, and pushes a `vendor_tools.state` again as an install or a
//! sign-in moves on. Signing out and removing a tool are not messages yet.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// A vendor's tool. The spelling is the one of `provider_name`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum VendorToolName {
    ClaudeCode,
    Codex,
}

/// How far the install of a tool is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(tag = "type", rename_all = "snake_case")]
pub enum InstallStage {
    /// The tool is not on the server.
    NotInstalled,
    /// The release is being downloaded and checked.
    Downloading {
        /// How much of the download is done, 0 to 100.
        percent: u8,
    },
    /// The tool is installed.
    Installed,
    /// The install or the update did not finish.
    Failed {
        /// Why, in words for the admin.
        reason: String,
    },
}

/// How far the sign-in of a tool is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(tag = "type", rename_all = "snake_case")]
pub enum SignInStage {
    /// Not checked yet, for example because the tool is not installed.
    Unknown,
    /// The tool is installed and nobody is signed in.
    SignedOut,
    /// A sign-in has started and waits for the person.
    Waiting {
        /// Names this sign-in. A pasted code or a cancel carries it, so a
        /// stale one cannot reach a newer sign-in.
        sign_in_attempt_id: String,
        /// The page the person opens to sign in.
        link: Option<String>,
        /// The code shown to the person, which they type on that page, when
        /// the vendor gives one.
        user_code: Option<String>,
        /// Whether the page gives a code that the person pastes back.
        needs_pasted_code: bool,
    },
    /// Someone is signed in.
    SignedIn,
    /// The sign-in did not finish.
    Failed {
        /// Why, in words for the admin.
        reason: String,
    },
}

/// The vendor's own warning about signing in, which the admin page states
/// beside the sign-in action, before the admin starts it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SignInWarning {
    /// The warning, in the vendor's words.
    pub warning_text: String,
    /// The vendor's documentation page about it, when there is one.
    pub documentation_link: Option<String>,
}

/// One tool as the admin panel shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolState {
    pub tool_name: VendorToolName,
    /// The vendor's warning about signing in. Codex has one; Claude Code has
    /// none.
    pub sign_in_warning: Option<SignInWarning>,
    /// The version this build installs, fixed in the code.
    pub fixed_version: String,
    /// The version on the server, or `None` when not installed. The page
    /// offers an update when it differs from `fixed_version`.
    pub installed_version: Option<String>,
    pub install: InstallStage,
    pub sign_in: SignInStage,
}

/// Admin to server: list the state of every tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct VendorToolsList {}

impl Message for VendorToolsList {
    const TYPE: &'static str = "vendor_tools.list";
}

/// Server to admin: the state of every tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolsStates {
    pub tools: Vec<VendorToolState>,
}

impl Message for VendorToolsStates {
    const TYPE: &'static str = "vendor_tools.states";
}

/// Admin to server: install the fixed version of a tool. The download's
/// SHA-256 is checked against the one pinned in the code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolInstall {
    pub tool_name: VendorToolName,
}

impl Message for VendorToolInstall {
    const TYPE: &'static str = "vendor_tools.install";
}

/// Admin to server: update an installed tool to the fixed version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolUpdate {
    pub tool_name: VendorToolName,
}

impl Message for VendorToolUpdate {
    const TYPE: &'static str = "vendor_tools.update";
}

/// Admin to server: start the sign-in of a tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolSignIn {
    pub tool_name: VendorToolName,
}

impl Message for VendorToolSignIn {
    const TYPE: &'static str = "vendor_tools.sign_in";
}

/// Admin to server: the code the person pasted back from the sign-in page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolSignInCode {
    pub tool_name: VendorToolName,
    /// The sign-in the code belongs to, from `SignInStage::Waiting`.
    pub sign_in_attempt_id: String,
    pub pasted_code: String,
}

impl Message for VendorToolSignInCode {
    const TYPE: &'static str = "vendor_tools.sign_in_code";
}

/// Admin to server: stop a sign-in that waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolSignInCancel {
    pub tool_name: VendorToolName,
    /// The sign-in to stop, from `SignInStage::Waiting`.
    pub sign_in_attempt_id: String,
}

impl Message for VendorToolSignInCancel {
    const TYPE: &'static str = "vendor_tools.sign_in_cancel";
}

/// Server to admin: the state of one tool. The answer to an install, an
/// update or a sign-in step, and pushed again as they move on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolStateChanged {
    pub state: VendorToolState,
}

impl Message for VendorToolStateChanged {
    const TYPE: &'static str = "vendor_tools.state";
}

/// Server to admin: a request was not carried out, for example because the
/// tool is busy or the platform is not supported.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VendorToolRefused {
    pub tool_name: VendorToolName,
    pub reason: String,
}

impl Message for VendorToolRefused {
    const TYPE: &'static str = "vendor_tools.refused";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Envelope, MessageId};

    #[test]
    fn install_round_trips() {
        let install = VendorToolInstall {
            tool_name: VendorToolName::ClaudeCode,
        };
        let envelope = Envelope::new(MessageId(1), &install).unwrap();
        assert_eq!(envelope.kind, "vendor_tools.install");
        assert_eq!(envelope.body["tool_name"], "claude_code");
        assert_eq!(
            envelope.decode::<VendorToolInstall>().unwrap().unwrap(),
            install
        );
    }

    #[test]
    fn waiting_state_round_trips() {
        let changed = VendorToolStateChanged {
            state: VendorToolState {
                tool_name: VendorToolName::Codex,
                sign_in_warning: Some(SignInWarning {
                    warning_text: "A warning".to_string(),
                    documentation_link: Some("https://example.com/docs".to_string()),
                }),
                fixed_version: "0.174.0".to_string(),
                installed_version: Some("0.170.0".to_string()),
                install: InstallStage::Installed,
                sign_in: SignInStage::Waiting {
                    sign_in_attempt_id: "attempt-1".to_string(),
                    link: Some("https://example.com/device".to_string()),
                    user_code: Some("ABCD-1234".to_string()),
                    needs_pasted_code: false,
                },
            },
        };
        let envelope = Envelope::new(MessageId(2), &changed).unwrap();
        assert_eq!(envelope.kind, "vendor_tools.state");
        assert_eq!(envelope.body["state"]["sign_in"]["type"], "waiting");
        assert_eq!(
            envelope
                .decode::<VendorToolStateChanged>()
                .unwrap()
                .unwrap(),
            changed
        );
    }
}

//! The releases of the vendors' tools this build installs: the fixed version of
//! each, where its release is downloaded and the SHA-256 it must have.
//!
//! The hashes are pinned here. They were taken from the vendor's own release
//! when the version was pinned, and the vendor's signature was checked by hand
//! then:
//!
//! - Claude Code: the `checksum` of each platform in the release's
//!   `manifest.json`. That manifest is signed by Anthropic
//!   (`manifest.json.sig`, key `31DD DE24 DDFA B679 F42D 7BD2 BAA9 29FF 1A7E
//!   CACE`, published at `downloads.claude.ai/keys/claude-code.asc`), and the
//!   signature was verified with GnuPG.
//! - Codex: the SHA-256 of the `codex-<platform>.tar.gz` asset of the GitHub
//!   release `rust-v0.174.0`. The assets were downloaded and hashed, and the
//!   hash equals the digest GitHub lists. The signature was checked by hand
//!   on 19 Dec 2026 with cosign v3.1.7 (`cosign verify-blob`, old bundle
//!   format, as `gh attestation verify` rejects it). The release's
//!   `codex-<platform>.sigstore` bundle signs the program inside the pinned
//!   archive. The streamed program verified for both platforms. The signer is
//!   `https://github.com/openai/codex/.github/workflows/rust-release.yml@refs/tags/rust-v0.174.0`,
//!   issued for GitHub Actions (`https://token.actions.githubusercontent.com`).
//!
//! Pinning a new version means changing the version, the address and the hash
//! of every platform together.

use std::path::PathBuf;

use heem_protocol::vendor_tools::VendorToolName;

/// The Claude Code version this build installs.
pub const CLAUDE_CODE_VERSION: &str = "2.1.348";
/// The Codex version this build installs.
pub const CODEX_VERSION: &str = "0.174.0";

/// How a release file turns into the tool's program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packaging {
    /// The file is the program.
    Program,
    /// A `.tar.gz` that holds the program as its one file.
    GzippedTar,
}

/// One release file to download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The version the file holds.
    pub version: String,
    pub download_address: String,
    /// The SHA-256 the file must have, in lower-case hex.
    pub sha256: String,
    pub packaging: Packaging,
}

/// The version of a tool this build installs.
pub fn fixed_version(tool: VendorToolName) -> &'static str {
    match tool {
        VendorToolName::ClaudeCode => CLAUDE_CODE_VERSION,
        VendorToolName::Codex => CODEX_VERSION,
    }
}

/// The name a tool is stored under and its folder is named after.
pub fn tool_key(tool: VendorToolName) -> &'static str {
    match tool {
        VendorToolName::ClaudeCode => "claude_code",
        VendorToolName::Codex => "codex",
    }
}

/// The name of the tool's program.
pub fn program_name(tool: VendorToolName) -> &'static str {
    match tool {
        VendorToolName::ClaudeCode => "claude",
        VendorToolName::Codex => "codex",
    }
}

/// The folder the tool lives in, in the server's data folder. Always absolute,
/// also for a relative data folder: the tool's program path and home folder
/// come from it, and a tool may change its working folder (the Codex
/// app-server does).
pub fn tool_folder(data_dir: &std::path::Path, tool: VendorToolName) -> PathBuf {
    let folder = data_dir.join("tools").join(tool_key(tool));
    std::path::absolute(&folder).unwrap_or(folder)
}

/// The tool's own home folder: where it keeps its credential and settings.
/// Passed as `CLAUDE_CONFIG_DIR` or `CODEX_HOME`.
pub fn home_folder(data_dir: &std::path::Path, tool: VendorToolName) -> PathBuf {
    tool_folder(data_dir, tool).join("home")
}

/// The name of the environment variable that points a tool at its home folder.
pub fn home_variable(tool: VendorToolName) -> &'static str {
    match tool {
        VendorToolName::ClaudeCode => "CLAUDE_CONFIG_DIR",
        VendorToolName::Codex => "CODEX_HOME",
    }
}

/// The pinned release of a tool for a platform, as `std::env::consts` names it.
/// `None` when the platform is not supported.
pub fn pinned_release(tool: VendorToolName, os: &str, arch: &str) -> Option<Release> {
    if os != "linux" {
        return None;
    }
    let (address, sha256, packaging) = match (tool, arch) {
        (VendorToolName::ClaudeCode, "x86_64") => (
            "https://downloads.claude.ai/claude-code-releases/2.1.348/linux-x64/claude",
            "4b9d91c439fe61367d06c797a894a59838b82b8b381425660361cf04cfcc5257",
            Packaging::Program,
        ),
        (VendorToolName::ClaudeCode, "aarch64") => (
            "https://downloads.claude.ai/claude-code-releases/2.1.348/linux-arm64/claude",
            "e39ac5dcb574a0bb2055c2e1b192f9ec81e4a2b9d42fd07e7fa119d04f06f8ee",
            Packaging::Program,
        ),
        (VendorToolName::Codex, "x86_64") => (
            "https://github.com/openai/codex/releases/download/rust-v0.174.0/codex-x86_64-unknown-linux-musl.tar.gz",
            "f724403204e9c42ce4d4f7d4a3de15b1d7aadb267cd0dd86e1f8d6e6da54aca1",
            Packaging::GzippedTar,
        ),
        (VendorToolName::Codex, "aarch64") => (
            "https://github.com/openai/codex/releases/download/rust-v0.174.0/codex-aarch64-unknown-linux-musl.tar.gz",
            "0e9d1672dababe7ff0acdb78126d44faefaba7481805e7f1adad6f96e371275f",
            Packaging::GzippedTar,
        ),
        _ => return None,
    };
    Some(Release {
        version: fixed_version(tool).to_string(),
        download_address: address.to_string(),
        sha256: sha256.to_string(),
        packaging,
    })
}

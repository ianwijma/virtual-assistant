//! The server this device joined, kept in `server.json` in the app's data
//! folder: its address, the pinned fingerprint of its key, and the credential.
//!
//! A private file (mode 0600) for now, not the OS secure storage yet.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// What is kept about the server. No `Debug`: it holds the credential.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct StoredServer {
    /// A host, or host and port.
    pub address: String,
    /// The fingerprint of the server's key.
    pub pin: Option<String>,
    /// The credential the server granted.
    pub credential: Option<String>,
}

/// Where the file lives, in the app's data folder.
pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("server.json")
}

/// The kept server. None when there is no file, or it cannot be read.
pub fn read(path: &Path) -> Option<StoredServer> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keep the server, as a file only its owner can read.
pub fn write(path: &Path, server: &StoredServer) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(server)?;
    write_private(path, &text)
}

#[cfg(unix)]
fn write_private(path: &Path, text: &str) -> io::Result<()> {
    use std::fs::{OpenOptions, Permissions};
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    // A private temporary file next to the target, renamed over it, so the
    // credential is never readable and a crash never leaves half a file.
    let temporary = path.with_extension("json.tmp");
    let written = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)?;
        // The mode above holds only for a new file.
        file.set_permissions(Permissions::from_mode(0o600))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

#[cfg(not(unix))]
fn write_private(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_server_reads_back_and_is_private() {
        let dir = std::env::temp_dir().join(format!("heem-stored-server-{}", std::process::id()));
        let file = path(&dir);
        let server = StoredServer {
            address: "heem.local:8443".to_owned(),
            pin: Some("ab12".to_owned()),
            credential: Some("secret".to_owned()),
        };
        write(&file, &server).unwrap();
        let back = read(&file).unwrap();
        assert_eq!(back.address, "heem.local:8443");
        assert_eq!(back.pin.as_deref(), Some("ab12"));
        assert_eq!(back.credential.as_deref(), Some("secret"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

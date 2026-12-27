//! The server this device joined, kept in `server.json` in the app's data
//! folder: its address and the pinned fingerprint of its key. The credential
//! is not here; it lives in the device store.
//!
//! A private file (mode 0600).

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::lock;

/// What is kept about the server.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StoredServer {
    /// A host, or host and port.
    pub address: String,
    /// The fingerprint of the server's key.
    pub pin: Option<String>,
}

/// An address in its one normal form, `host:port`: lower case, always with the
/// port, an IPv6 host in brackets, and a name without a last dot. Two texts for
/// the same address give the same form.
pub fn normal_address(address: &str) -> String {
    let address = address.trim().to_ascii_lowercase();
    if let Ok(ip) = address
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
    {
        return SocketAddr::new(ip, 443).to_string();
    }
    if let Ok(socket) = address.parse::<SocketAddr>() {
        return socket.to_string();
    }
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, port),
        _ => (address.as_str(), "443"),
    };
    let host = host.strip_suffix('.').unwrap_or(host);
    format!("{host}:{port}")
}

/// The server the page chose, and the one kept in the file. A choice is kept
/// only once a Heem server has welcomed the device there: until then the kept
/// one stays, and a key that something else showed is forgotten.
pub struct ServerChoice {
    file: PathBuf,
    chosen: Arc<Mutex<StoredServer>>,
    kept: Mutex<StoredServer>,
}

impl ServerChoice {
    /// The choice at the start of the app: the kept server, if there is one.
    pub fn new(file: PathBuf, kept: Option<StoredServer>) -> Self {
        let kept = kept.unwrap_or_default();
        Self {
            file,
            chosen: Arc::new(Mutex::new(kept.clone())),
            kept: Mutex::new(kept),
        }
    }

    /// The chosen server, for who follows it.
    pub fn chosen(&self) -> Arc<Mutex<StoredServer>> {
        self.chosen.clone()
    }

    /// The page chose this server. Gives the key to pin. A fingerprint from the
    /// page wins. Without one, the kept address and every address in
    /// `addresses_of` the kept key keep that key; another address starts with
    /// none (trust on first use).
    pub fn choose(
        &self,
        address: &str,
        fingerprint: Option<String>,
        addresses_of: impl FnOnce(&str) -> Vec<String>,
    ) -> Option<String> {
        let pin = fingerprint.or_else(|| {
            let kept = lock(&self.kept).clone();
            let pin = kept.pin?;
            let chosen = normal_address(address);
            let known = normal_address(&kept.address) == chosen
                || addresses_of(&pin)
                    .iter()
                    .any(|address| normal_address(address) == chosen);
            known.then_some(pin)
        });
        *lock(&self.chosen) = StoredServer {
            address: address.to_owned(),
            pin: pin.clone(),
        };
        pin
    }

    /// A Heem server with this key welcomed the device at the chosen address:
    /// keep both.
    pub fn welcomed(&self, pin: Option<String>) {
        let server = {
            let mut chosen = lock(&self.chosen);
            chosen.pin = pin;
            chosen.clone()
        };
        match write(&self.file, &server) {
            Ok(()) => *lock(&self.kept) = server,
            Err(error) => eprintln!("heem: could not keep server.json: {error}"),
        }
    }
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

/// Replace a JSON file with `text`, as a file only its owner can read.
#[cfg(unix)]
pub(crate) fn write_private(path: &Path, text: &str) -> io::Result<()> {
    use std::fs::{OpenOptions, Permissions};
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    // A private temporary file next to the target, renamed over it, so the
    // file is never readable by others and a crash never leaves half a file.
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
pub(crate) fn write_private(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept_at(address: &str, file: PathBuf) -> ServerChoice {
        let kept = StoredServer {
            address: address.to_owned(),
            pin: Some("old-pin".to_owned()),
        };
        ServerChoice::new(file, Some(kept))
    }

    /// Only the address of the set-up is known.
    fn no_others(_key: &str) -> Vec<String> {
        Vec::new()
    }

    #[test]
    fn a_known_address_keeps_its_key_however_it_is_written() {
        let nowhere = || PathBuf::from("/nonexistent/server.json");
        for (kept, typed) in [
            ("192.168.1.20:443", "192.168.1.20"),
            ("192.168.1.20", "192.168.1.20:443"),
            ("home.local:8443", "Home.Local.:8443"),
            ("[fd00::20]:443", "[FD00:0::20]"),
            ("[fd00::20]:443", "fd00::20"),
        ] {
            let pin = kept_at(kept, nowhere()).choose(typed, None, no_others);
            assert_eq!(pin.as_deref(), Some("old-pin"), "{kept} and {typed}");
        }
        let kept = kept_at("192.168.1.20:443", nowhere());
        assert_eq!(kept.choose("192.168.1.20:8443", None, no_others), None);
        assert_eq!(kept.choose("192.168.1.21", None, no_others), None);
        let given = kept.choose("192.168.1.20", Some("new".to_owned()), no_others);
        assert_eq!(given.as_deref(), Some("new"));
    }

    #[test]
    fn an_address_the_server_told_keeps_its_key_too() {
        let set_up_away = kept_at("100.64.0.9:443", PathBuf::from("/nonexistent/server.json"));
        let told = |key: &str| {
            assert_eq!(key, "old-pin");
            vec!["192.168.1.20:443".to_owned(), "home.local:443".to_owned()]
        };
        let pin = set_up_away.choose("Home.local", None, told);
        assert_eq!(pin.as_deref(), Some("old-pin"));
        assert_eq!(set_up_away.choose("other.local", None, told), None);
    }

    #[test]
    fn the_first_key_is_kept_only_after_a_welcome() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path());
        let choice = ServerChoice::new(file.clone(), None);
        // Something there takes the connection and never welcomes the device.
        assert_eq!(choice.choose("192.168.1.20", None, no_others), None);
        assert!(read(&file).is_none());
        // Then the real server is there: its first key is trusted, and kept.
        assert_eq!(choice.choose("192.168.1.20", None, no_others), None);
        choice.welcomed(Some("home".to_owned()));
        assert_eq!(read(&file).unwrap().pin.as_deref(), Some("home"));
        let again = choice.choose("192.168.1.20:443", None, no_others);
        assert_eq!(again.as_deref(), Some("home"));
    }

    #[test]
    fn a_written_server_reads_back_and_is_private() {
        let dir = std::env::temp_dir().join(format!("heem-stored-server-{}", std::process::id()));
        let file = path(&dir);
        let server = StoredServer {
            address: "heem.local:8443".to_owned(),
            pin: Some("ab12".to_owned()),
        };
        write(&file, &server).unwrap();
        let back = read(&file).unwrap();
        assert_eq!(back.address, "heem.local:8443");
        assert_eq!(back.pin.as_deref(), Some("ab12"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! The vault: the one place for the server's secrets.
//!
//! A plain file, `vault.json`, that only the server's user can read. The shape
//! is `{"format":1,"secrets":{"<name>":"<value>"}}`, so that encryption can be
//! added later by changing the format number.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::files::write_private_atomic;

/// The format number written to the file.
const FORMAT: u32 = 1;

/// What the vault file holds on disk.
#[derive(Serialize, Deserialize)]
struct VaultFile {
    format: u32,
    secrets: BTreeMap<String, String>,
}

/// Why the vault could not be read or written.
#[derive(Debug)]
pub enum VaultError {
    /// The file could not be read or written.
    Io(io::Error),
    /// The file is not a vault, or is of a format this server does not know.
    Format(String),
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "vault file: {error}"),
            Self::Format(reason) => write!(f, "vault format: {reason}"),
        }
    }
}

impl std::error::Error for VaultError {}

impl From<io::Error> for VaultError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// The server's secrets. Clones share the same secrets.
#[derive(Clone)]
pub struct Vault {
    path: Arc<PathBuf>,
    secrets: Arc<Mutex<BTreeMap<String, String>>>,
}

impl Vault {
    /// Open the vault file, or create an empty vault when there is none yet.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, VaultError> {
        let path = path.as_ref().to_path_buf();
        let secrets = match fs::read_to_string(&path) {
            Ok(text) => {
                let file: VaultFile =
                    serde_json::from_str(&text).map_err(|e| VaultError::Format(e.to_string()))?;
                if file.format != FORMAT {
                    return Err(VaultError::Format(format!(
                        "unknown format {}",
                        file.format
                    )));
                }
                file.secrets
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let secrets = BTreeMap::new();
                write_file(&path, &secrets)?;
                secrets
            }
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            path: Arc::new(path),
            secrets: Arc::new(Mutex::new(secrets)),
        })
    }

    /// The secret stored under a name, if there is one.
    pub fn get(&self, name: &str) -> Option<String> {
        self.lock().get(name).cloned()
    }

    /// The names of the stored secrets, sorted. Never the values.
    pub fn names(&self) -> Vec<String> {
        self.lock().keys().cloned().collect()
    }

    /// Store a secret under a name, replacing any earlier one.
    pub fn set(&self, name: &str, value: &str) -> Result<(), VaultError> {
        let mut secrets = self.lock();
        let mut updated = secrets.clone();
        updated.insert(name.to_string(), value.to_string());
        write_file(&self.path, &updated)?;
        *secrets = updated;
        Ok(())
    }

    /// Remove a secret. Returns whether there was one.
    pub fn remove(&self, name: &str) -> Result<bool, VaultError> {
        let mut secrets = self.lock();
        let mut updated = secrets.clone();
        let existed = updated.remove(name).is_some();
        if existed {
            write_file(&self.path, &updated)?;
            *secrets = updated;
        }
        Ok(existed)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, String>> {
        // A panic while the lock was held cannot leave the map half changed.
        self.secrets.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Write the secrets to the vault file.
fn write_file(path: &Path, secrets: &BTreeMap<String, String>) -> Result<(), VaultError> {
    let file = VaultFile {
        format: FORMAT,
        secrets: secrets.clone(),
    };
    let text =
        serde_json::to_string_pretty(&file).map_err(|e| VaultError::Format(e.to_string()))?;
    write_private_atomic(path, text.as_bytes())?;
    Ok(())
}

//! Writing files that only the server's user may read.

use std::io::{self, Write};
use std::path::Path;

/// Write a file atomically: the bytes go to a new, exclusively created temporary
/// file in the same folder (readable by its owner only), which is then renamed
/// over the target. An existing file or symlink at a guessable name is never used.
pub fn write_private_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    // `NamedTempFile` is created with `create_new`, a random name and mode 0600.
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

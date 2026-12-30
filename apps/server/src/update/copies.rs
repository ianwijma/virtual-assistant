//! Copies of the database, made just before an update, so a failed update
//! can be undone. They sit in the `database-copies` folder of the data folder,
//! named `heem-<version>-<yyyymmddThhmmssZ>.db`. The folder is read each time:
//! nothing else remembers them.

use std::path::{Path, PathBuf};

use heem_core::ports::PortError;
use heem_core::version::Version;
use heem_protocol::ids::Timestamp;
use heem_protocol::update::DatabaseCopy;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

use crate::db::Database;

const COPIES_FOLDER: &str = "database-copies";
const NAME_TIME_FORMAT: &str = "%Y%m%dT%H%M%SZ";

/// The folder that holds the copies.
pub fn copies_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(COPIES_FOLDER)
}

/// The file name of a copy of `version`'s database made at `now`.
pub fn copy_file_name(version: &str, now: Timestamp) -> Result<String, PortError> {
    let made_at = jiff::Timestamp::from_millisecond(now.0)
        .map_err(|e| PortError::other(format!("bad time: {e}")))?;
    let stamp = made_at
        .to_zoned(TimeZone::UTC)
        .strftime(NAME_TIME_FORMAT)
        .to_string();
    Ok(format!("heem-{version}-{stamp}.db"))
}

/// Copy the database, taken at one moment: the connection is held, so writes
/// wait until the copy is done. `version` is the version that runs now, since
/// the copy holds its database. Returns the path of the copy.
pub fn make_copy(
    database: &Database,
    data_dir: &Path,
    version: &str,
    now: Timestamp,
) -> Result<PathBuf, PortError> {
    let folder = copies_dir(data_dir);
    std::fs::create_dir_all(&folder)
        .map_err(|e| PortError::other(format!("cannot make {}: {e}", folder.display())))?;
    let path = folder.join(copy_file_name(version, now)?);
    let target = path
        .to_str()
        .ok_or_else(|| PortError::other("the copy's path is not text"))?
        .to_owned();
    database.with(|connection| connection.execute("VACUUM INTO ?1", [&target]).map(|_| ()))?;
    Ok(path)
}

/// The copies in the folder, newest first. A file whose name is not a copy's
/// is skipped.
pub fn list_copies(data_dir: &Path) -> Vec<DatabaseCopy> {
    if !folder_is_real(data_dir) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(copies_dir(data_dir)) else {
        return Vec::new();
    };
    let mut copies: Vec<DatabaseCopy> = entries
        .flatten()
        .filter_map(|entry| {
            let file_name = entry.file_name().to_str()?.to_owned();
            let (version, made_at) = parse_copy_name(&file_name)?;
            let metadata = std::fs::symlink_metadata(entry.path()).ok()?;
            if !metadata.is_file() {
                return None;
            }
            let size_bytes = metadata.len();
            Some(DatabaseCopy {
                file_name,
                made_at,
                version,
                size_bytes,
            })
        })
        .collect();
    copies.sort_by(|a, b| {
        b.made_at
            .cmp(&a.made_at)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    copies
}

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Remove the copies made more than `removal_after_days` days before `now`.
/// Nothing is removed when it is `None`. Only files whose names are a copy's
/// are touched. Returns how many were removed.
pub fn remove_expired(data_dir: &Path, now: Timestamp, removal_after_days: Option<u16>) -> usize {
    let Some(days) = removal_after_days else {
        return 0;
    };
    let limit = now.0 - i64::from(days) * DAY_MS;
    let mut removed = 0;
    for copy in list_copies(data_dir) {
        if copy.made_at.0 >= limit {
            continue;
        }
        let path = copies_dir(data_dir).join(&copy.file_name);
        match std::fs::remove_file(&path) {
            Ok(()) => removed += 1,
            Err(error) => tracing::warn!("cannot remove {}: {error}", path.display()),
        }
    }
    removed
}

/// Remove one copy by its file name. The name must be a copy's name, with no
/// path part, and the file a regular file in the copies folder.
pub fn remove_copy(data_dir: &Path, file_name: &str) -> Result<(), String> {
    if file_name.contains(['/', '\\']) || file_name.contains("..") {
        return Err("that is not the name of a database copy".to_owned());
    }
    if parse_copy_name(file_name).is_none() {
        return Err("that is not the name of a database copy".to_owned());
    }
    if !folder_is_real(data_dir) {
        return Err("there is no database copies folder".to_owned());
    }
    let path = copies_dir(data_dir).join(file_name);
    match std::fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() => {
            std::fs::remove_file(&path).map_err(|e| format!("cannot remove the copy: {e}"))
        }
        _ => Err("that database copy does not exist".to_owned()),
    }
}

/// Whether the copies folder is a real folder, not a link to somewhere else.
fn folder_is_real(data_dir: &Path) -> bool {
    std::fs::symlink_metadata(copies_dir(data_dir)).is_ok_and(|metadata| metadata.is_dir())
}

/// The version and the time in a copy's file name.
fn parse_copy_name(file_name: &str) -> Option<(String, Timestamp)> {
    let stem = file_name.strip_prefix("heem-")?.strip_suffix(".db")?;
    let (version, stamp) = stem.rsplit_once('-')?;
    Version::parse(version)?;
    let moment = DateTime::strptime(NAME_TIME_FORMAT, stamp)
        .ok()?
        .to_zoned(TimeZone::UTC)
        .ok()?;
    Some((
        version.to_owned(),
        Timestamp(moment.timestamp().as_millisecond()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_and_foreign_files_skipped() {
        let (version, made_at) = parse_copy_name("heem-0.1.0-rc.2-20261219T101010Z.db").unwrap();
        assert_eq!(version, "0.1.0-rc.2");
        assert_eq!(made_at, Timestamp(1_797_675_010_000));
        assert!(parse_copy_name("heem-0.1.0-notatime.db").is_none());
        assert!(parse_copy_name("other.db").is_none());
    }

    #[test]
    fn expired_copies_are_removed_only_when_the_setting_is_on() {
        let folder = tempfile::tempdir().unwrap();
        let now = Timestamp(1_797_675_010_000);
        let made = |days: i64, version: &str| {
            let moment = jiff::Timestamp::from_millisecond(now.0 - days * DAY_MS).unwrap();
            let stamp = moment
                .to_zoned(TimeZone::UTC)
                .strftime(NAME_TIME_FORMAT)
                .to_string();
            let name = format!("heem-{version}-{stamp}.db");
            std::fs::create_dir_all(copies_dir(folder.path())).unwrap();
            std::fs::write(copies_dir(folder.path()).join(&name), b"copy").unwrap();
            name
        };
        let old = made(100, "0.1.0");
        let recent = made(10, "0.2.0");
        let foreign = copies_dir(folder.path()).join("notes.txt");
        std::fs::write(&foreign, b"mine").unwrap();

        assert_eq!(remove_expired(folder.path(), now, None), 0);
        assert!(copies_dir(folder.path()).join(&old).exists());

        assert_eq!(remove_expired(folder.path(), now, Some(90)), 1);
        assert!(!copies_dir(folder.path()).join(&old).exists());
        assert!(copies_dir(folder.path()).join(&recent).exists());
        assert!(foreign.exists());
    }
}

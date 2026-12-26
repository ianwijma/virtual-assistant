//! The system clipboard: a thread that polls it and pushes what was copied into
//! the person's log, and the write of a pasted item. One `arboard` handle is
//! shared, so what a paste puts on the clipboard stays served.
//!
//! A desktop only: a phone cannot read the clipboard in the background.

use std::sync::{Mutex, MutexGuard};

#[cfg(desktop)]
use std::sync::Arc;
#[cfg(desktop)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(desktop)]
use std::time::Duration;

#[cfg(desktop)]
use crate::clipboard_sources::{CopySources, SelectionOwner, SystemSources, same_owner};
#[cfg(desktop)]
use crate::figures::ConnectionSource;
#[cfg(desktop)]
use crate::storage::clipboard::StoredClipboardContent;

#[cfg(desktop)]
use heem_protocol::clipboard::{CLIPBOARD_COPIED, ClipboardItemId};
#[cfg(desktop)]
use heem_protocol::ids::{ChangeId, DeviceId, LogId, Timestamp};
#[cfg(desktop)]
use heem_protocol::sync::Change;

#[cfg(desktop)]
use crate::storage::DeviceStore;

/// How often the system clipboard is looked at.
#[cfg(desktop)]
const POLL_EVERY: Duration = Duration::from_millis(750);

/// The bytes of image and file copies are sent about every 4 seconds.
#[cfg(desktop)]
const UPLOAD_EVERY_TICKS: u64 = 5;

/// Local-only rows past the history limit are removed about every minute.
#[cfg(desktop)]
const PRUNE_EVERY_TICKS: u64 = 80;

/// The largest serialized `ClipboardCopied` that is queued for sync: half of the
/// WebSocket frame limit (16 MiB by default in axum and tokio-tungstenite; the
/// server sets none of its own), and far below the design's 50 MB.
#[cfg(desktop)]
const MAX_SYNCED_COPY_BYTES: usize = 8 * 1024 * 1024;

/// The text a paste put on the clipboard last. The watcher does not take it as
/// a new copy.
static LAST_PASTED_TEXT: Mutex<Option<String>> = Mutex::new(None);

/// What a paste of an image or a file put on the clipboard last: the hash of the
/// image's pixels, or the path of the file. The watcher does not take it as a new copy.
#[cfg(desktop)]
static LAST_PASTED_CONTENT: Mutex<Option<String>> = Mutex::new(None);

#[cfg(desktop)]
static SYSTEM_CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Put text, and its html when there is any, on the system clipboard.
#[cfg(desktop)]
pub fn write_to_system(plain_text: &str, html: Option<&str>) -> Result<(), String> {
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
    }
    let clipboard = guard.as_mut().ok_or("no system clipboard")?;
    match html {
        Some(html) => clipboard.set().html(html, Some(plain_text)),
        None => clipboard.set_text(plain_text.to_owned()),
    }
    .map_err(|error| error.to_string())?;
    *lock(&LAST_PASTED_TEXT) = Some(plain_text.to_owned());
    Ok(())
}

/// A phone has no clipboard to write from the device's own side.
#[cfg(not(desktop))]
pub fn write_to_system(_plain_text: &str, _html: Option<&str>) -> Result<(), String> {
    Err("the system clipboard is not available here".to_owned())
}

/// The secret texts the app wrote that may still be on the clipboard, such as
/// login codes. Changed and read only under the `SYSTEM_CLIPBOARD` lock, so a
/// read is wholly before or after a write: each read tells, with the text it
/// read, whether that text is the app's own secret. Copies in a row each stay
/// marked until a read finds other text, so a person's own copy afterwards
/// counts as usual.
#[cfg(desktop)]
static SECRET_TEXTS: Mutex<SecretTexts> = Mutex::new(SecretTexts(Vec::new()));

#[cfg(desktop)]
struct SecretTexts(Vec<String>);

#[cfg(desktop)]
impl SecretTexts {
    /// The app puts this secret on the clipboard.
    fn written(&mut self, plain_text: &str) {
        if !self.0.iter().any(|secret| secret == plain_text) {
            self.0.push(plain_text.to_owned());
        }
    }

    /// The clipboard holds this text now: whether it is one of the app's
    /// secrets. The secrets that are no longer there are let go.
    fn read(&mut self, text: Option<&str>) -> bool {
        self.0.retain(|secret| Some(secret.as_str()) == text);
        !self.0.is_empty()
    }
}

/// Put a secret text on the system clipboard with the password manager's
/// hint (`x-kde-passwordManagerHint`, and its like on Windows and macOS), so the
/// desktop's clipboard managers keep it out of their history as well. It is
/// marked under the clipboard's lock, so this app's own watcher never takes it
/// as a copy; a write that fails leaves the marks as they were.
#[cfg(desktop)]
pub fn write_secret_to_system(plain_text: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    use arboard::SetExtApple;
    #[cfg(target_os = "linux")]
    use arboard::SetExtLinux;
    #[cfg(target_os = "windows")]
    use arboard::SetExtWindows;

    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
    }
    let clipboard = guard.as_mut().ok_or("no system clipboard")?;
    let mut secrets = lock(&SECRET_TEXTS);
    let before = secrets.0.clone();
    secrets.written(plain_text);
    let written = clipboard
        .set()
        .exclude_from_history()
        .text(plain_text.to_owned())
        .map_err(|error| error.to_string());
    if written.is_err() {
        secrets.0 = before;
    }
    written
}

#[cfg(not(desktop))]
pub fn write_secret_to_system(_plain_text: &str) -> Result<(), String> {
    Err("the system clipboard is not available here".to_owned())
}

/// Put an image, as PNG or JPEG bytes, on the system clipboard.
#[cfg(desktop)]
pub fn write_image_to_system(image_bytes: &[u8]) -> Result<(), String> {
    let (width, height, rgba) = crate::clipboard_contents::rgba_from_image(image_bytes)
        .map_err(|error| error.to_string())?;
    let signature = crate::clipboard_contents::sha256_hex(&rgba);
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
    }
    let clipboard = guard.as_mut().ok_or("no system clipboard")?;
    clipboard
        .set_image(arboard::ImageData {
            width,
            height,
            bytes: rgba.into(),
        })
        .map_err(|error| error.to_string())?;
    *lock(&LAST_PASTED_CONTENT) = Some(signature);
    Ok(())
}

/// Put a list of files on the system clipboard, as a file manager does.
#[cfg(desktop)]
pub fn write_files_to_system(paths: &[std::path::PathBuf]) -> Result<(), String> {
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
    }
    let clipboard = guard.as_mut().ok_or("no system clipboard")?;
    clipboard
        .set()
        .file_list(paths)
        .map_err(|error| error.to_string())?;
    *lock(&LAST_PASTED_CONTENT) = paths
        .first()
        .map(|path| path.to_string_lossy().into_owned());
    Ok(())
}

#[cfg(not(desktop))]
pub fn write_image_to_system(_png_bytes: &[u8]) -> Result<(), String> {
    Err("the system clipboard is not available here".to_owned())
}

#[cfg(not(desktop))]
pub fn write_files_to_system(_paths: &[std::path::PathBuf]) -> Result<(), String> {
    Err("the system clipboard is not available here".to_owned())
}

/// What is on the system clipboard now.
#[cfg(desktop)]
#[derive(Clone, PartialEq)]
enum SystemCopy {
    Text {
        text: Option<String>,
        html: Option<String>,
    },
    Image {
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    /// The first regular file of a copied file list.
    File(std::path::PathBuf),
    /// A secret text the app wrote itself, such as a login code: never kept.
    Secret,
}

/// What a read of one kind found: `Some(None)` when the clipboard holds none
/// of that kind, `None` when it could not be read, for instance while another
/// program holds the clipboard. `unknown_is_missing`: the read gives `Unknown`
/// when the kind is simply not there, as arboard 3.7's HTML read on Windows
/// does; there a busy clipboard is still a failure.
#[cfg(desktop)]
fn found<T>(read: Result<T, arboard::Error>, unknown_is_missing: bool) -> Option<Option<T>> {
    match read {
        Ok(found) => Some(Some(found)),
        Err(arboard::Error::Unknown { .. }) if unknown_is_missing => Some(None),
        Err(arboard::Error::ClipboardOccupied | arboard::Error::Unknown { .. }) => None,
        Err(_) => Some(None),
    }
}

/// How arboard 3.7 words the `Unknown` it gives on X11 when the owner answered
/// with another kind than the one asked for. `xclip` does that: it sends what it
/// holds whatever is asked. A busy or unreachable clipboard is worded otherwise.
#[cfg(desktop)]
const ANSWERED_WITH_ANOTHER_KIND: &str = "incorrect type received from clipboard";

/// `found`, for the reads besides the text: an answer of another kind means the
/// clipboard holds none of this one. The text read does not take this, so a text
/// that was not read never lets go of the app's secrets.
#[cfg(desktop)]
fn found_besides_text<T>(
    read: Result<T, arboard::Error>,
    unknown_is_missing: bool,
) -> Option<Option<T>> {
    match read {
        Err(arboard::Error::Unknown { description })
            if description == ANSWERED_WITH_ANOTHER_KIND =>
        {
            Some(None)
        }
        read => found(read, unknown_is_missing),
    }
}

/// What is on the system clipboard now: a file, else text and html, else an
/// image. `None` when it cannot be read: the watcher then records nothing for
/// this change, and the app's secrets stay marked.
#[cfg(desktop)]
fn read_system() -> Option<SystemCopy> {
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = arboard::Clipboard::new().ok();
    }
    let clipboard = guard.as_mut()?;
    if let Some(file) = found_besides_text(clipboard.get().file_list(), false)?
        .and_then(|files| files.into_iter().find(|file| file.is_file()))
    {
        lock(&SECRET_TEXTS).read(None);
        return Some(SystemCopy::File(file));
    }
    let text = found(clipboard.get_text(), false)?.filter(|text| !text.is_empty());
    if lock(&SECRET_TEXTS).read(text.as_deref()) {
        return Some(SystemCopy::Secret);
    }
    // On Linux and macOS a missing kind is `ContentNotAvailable`; on Windows
    // a clipboard without HTML gives `Unknown`, so a plain-text copy counts.
    let html = found_besides_text(clipboard.get().html(), cfg!(target_os = "windows"))?
        .filter(|html| !html.is_empty());
    if text.is_none()
        && html.is_none()
        && let Some(image) = found_besides_text(clipboard.get_image(), false)?
    {
        return Some(SystemCopy::Image {
            width: image.width,
            height: image.height,
            rgba: image.bytes.into_owned(),
        });
    }
    Some(SystemCopy::Text { text, html })
}

#[cfg(desktop)]
fn now() -> Timestamp {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    Timestamp(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

/// Start the watcher thread. It does nothing while no person is signed in on
/// this device, and what was on the clipboard before it started is not taken.
#[cfg(desktop)]
pub fn start(store: Arc<DeviceStore>, connection: ConnectionSource) {
    let spawned = std::thread::Builder::new()
        .name("clipboard-watch".to_owned())
        .spawn(move || {
            let mut seen: Option<SystemCopy> = read_system();
            let uploading = Arc::new(AtomicBool::new(false));
            let mut tick: u64 = 0;
            loop {
                std::thread::sleep(POLL_EVERY);
                tick += 1;
                if tick.is_multiple_of(UPLOAD_EVERY_TICKS) {
                    upload_in_background(&store, &connection, &uploading);
                }
                if tick.is_multiple_of(PRUNE_EVERY_TICKS) {
                    prune_local_only(&store);
                }
                // The owner before the read, so the hint can be shown to come from the same copy.
                let owner_before = SystemSources.selection_owner();
                let Some(current) = read_system() else {
                    continue;
                };
                if seen.as_ref() == Some(&current) {
                    continue;
                }
                seen = Some(current.clone());
                if let Err(error) = keep_copy(
                    &store,
                    &current,
                    &SystemSources,
                    owner_before,
                    heem_protocol::clipboard::MAX_CLIPBOARD_CONTENT_BYTES,
                ) {
                    eprintln!("heem: could not keep what was copied: {error}");
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("heem: could not start the clipboard watcher: {error}");
    }
}

/// Send the bytes of the device's own copies to the server, one run at a time.
#[cfg(desktop)]
fn upload_in_background(
    store: &Arc<DeviceStore>,
    connection: &ConnectionSource,
    uploading: &Arc<AtomicBool>,
) {
    if uploading.swap(true, Ordering::SeqCst) {
        return;
    }
    let (store, connection, uploading) = (store.clone(), connection.clone(), uploading.clone());
    tauri::async_runtime::spawn(async move {
        if let Err(error) = crate::clipboard_contents::upload_pending(&store, &connection).await {
            // The next run tries again, for instance when the server is not reachable.
            eprintln!("heem: could not send clipboard content: {error}");
        }
        uploading.store(false, Ordering::SeqCst);
    });
}

/// Remove the rows kept on this device only that the history limit has passed,
/// and the content files that no row names any more.
#[cfg(desktop)]
fn prune_local_only(store: &DeviceStore) {
    if let Err(error) = store.prune_local_only_clipboard_items(now().0) {
        eprintln!("heem: could not prune the clipboard history: {error}");
    }
    store.remove_orphan_clipboard_content_files();
}

/// The text a copy of an image or a file is known by in the pasted-marker: the
/// hash of the pixels, or the path.
#[cfg(desktop)]
fn content_signature(current: &SystemCopy) -> Option<String> {
    match current {
        SystemCopy::Image { rgba, .. } => Some(crate::clipboard_contents::sha256_hex(rgba)),
        SystemCopy::File(path) => Some(path.to_string_lossy().into_owned()),
        SystemCopy::Text { .. } | SystemCopy::Secret => None,
    }
}

/// Keep a copy in the device's history and queue it for the person's log.
#[cfg(desktop)]
fn keep_copy(
    store: &Arc<DeviceStore>,
    current: &SystemCopy,
    sources: &dyn CopySources,
    owner_before: SelectionOwner,
    max_content_bytes: u64,
) -> Result<(), heem_core::ports::PortError> {
    let (text, html) = match current {
        SystemCopy::Text { text, html } => (text, html),
        // A secret the app wrote is never kept, in history or for sync.
        SystemCopy::Secret => return Ok(()),
        _ => (&None, &None),
    };
    // What a paste put there is not a new copy. Once the clipboard holds
    // something else, or is empty, the marker is cleared, so copying that text by hand later counts.
    {
        let signature = content_signature(current);
        let mut pasted_content = lock(&LAST_PASTED_CONTENT);
        if signature.is_some() && *pasted_content == signature {
            return Ok(());
        }
        *pasted_content = None;
    }
    {
        let mut pasted = lock(&LAST_PASTED_TEXT);
        if text.is_none() && html.is_none() {
            *pasted = None;
            if matches!(current, SystemCopy::Text { .. }) {
                return Ok(());
            }
        } else if pasted.is_some() && (*text == *pasted || (text.is_none() && *html == *pasted)) {
            // Compare the text, and the html when there is no text.
            return Ok(());
        } else {
            *pasted = None;
        }
    }
    // Read before the sign-in, so a sign-out in between makes the write below do nothing.
    let generation = store.reset_generation();
    let (Some(person), Some(kept)) = (store.signed_in_person()?, store.signed_in_generation()?)
    else {
        return Ok(());
    };
    let item_id = ClipboardItemId(uuid::Uuid::new_v4().to_string());
    let captured = match current {
        SystemCopy::Text { .. } | SystemCopy::Secret => None,
        SystemCopy::Image {
            width,
            height,
            rgba,
        } => Some(crate::clipboard_contents::captured_image(
            *width,
            *height,
            rgba,
            max_content_bytes,
        )?),
        SystemCopy::File(path) => {
            match crate::clipboard_contents::captured_file(path, max_content_bytes)? {
                Some(captured) => Some(captured),
                None => return Ok(()),
            }
        }
    };
    let (plain_text, content_kind) = match &captured {
        Some(captured) => (
            Some(captured.plain_text.as_str()),
            Some(captured.content_kind),
        ),
        None => (text.as_deref(), None),
    };
    // A lookup that failed counts as a password manager's copy, and so does a
    // clipboard that changed while the hint was read: the copy stays local. So does
    // an owner that changed, or cannot be read, between the text and the hint: the
    // text may be a password that was swapped out while the hint was looked up.
    let from_password_manager = sources.copied_by_password_manager()
        || !same_owner(owner_before, sources.selection_owner())
        || !sources.clipboard_unchanged(&|| read_system().as_ref() == Some(current));
    let mut copied = heem_core::clipboard::copied_event(
        item_id.clone(),
        plain_text,
        if captured.is_some() {
            None
        } else {
            html.as_deref()
        },
        sources.active_application_name(),
        DeviceId(kept.device.0.clone()),
        now(),
        from_password_manager,
    );
    if copied.plain_text.is_empty() {
        return Ok(());
    }
    let mut stored = crate::device_clipboard::stored_item(&copied);
    if let Some(content_kind) = content_kind {
        content_kind.clone_into(&mut copied.content_kind);
        content_kind.clone_into(&mut stored.content_kind);
    }
    // Content over the limit stays on this device, bytes included, so it can be pasted here.
    let mut too_large_content = false;
    let mut staged = None;
    if let Some(mut captured) = captured {
        // The file is staged first and published with the row, under the store's lock, so
        // an upload never finds a row without its bytes and a sign-out leaves no file.
        staged = Some(captured.stage(store, &item_id.0, max_content_bytes)?);
        too_large_content = captured.local_only;
        let content = captured.content;
        copied.content = Some(content.clone());
        stored.content = Some(StoredClipboardContent {
            media_type: content.media_type,
            file_name: content.file_name,
            size_bytes: content.size_bytes,
            content_sha256: content.content_sha256,
            local_file_name: Some(item_id.0.clone()),
            uploaded_at_ms: None,
        });
    }
    let change = match copy_change(person, &item_id, &copied) {
        Ok(change) => change,
        Err(error) => {
            if let Some((temp_path, _)) = &staged {
                let _ = std::fs::remove_file(temp_path);
            }
            return Err(error);
        }
    };
    if (from_password_manager && !syncs_password_manager_copies(store, &kept.device.0))
        || too_large_content
        || too_large_to_sync(&change)
    {
        // Kept in the local history only: a password stays on this device unless the
        // device setting says to sync it, and the relay would retry an oversized push
        // forever.
        store.capture_local_clipboard_copy(generation, &stored, staged.as_ref())?;
        return Ok(());
    }
    // The relay pushes the outbox about once a second while connected.
    store.capture_clipboard_copy(generation, &stored, &change, staged.as_ref())?;
    Ok(())
}

/// Whether this device's setting says to sync the copies a password manager makes.
/// Off when the setting is not held.
#[cfg(desktop)]
fn syncs_password_manager_copies(store: &DeviceStore, device_id: &str) -> bool {
    store.setting_values().is_ok_and(|values| {
        values.iter().any(|stored| {
            stored.setting_key == "sync_password_manager_copies"
                && matches!(&stored.owner, heem_core::settings::SettingOwner::Device(device) if device.0 == device_id)
                && stored.value == serde_json::Value::Bool(true)
        })
    })
}

/// Whether a copy's serialized event is too big to push.
#[cfg(desktop)]
fn too_large_to_sync(change: &Change) -> bool {
    serde_json::to_vec(&change.data).map_or(true, |bytes| bytes.len() > MAX_SYNCED_COPY_BYTES)
}

/// The change that sends a copy to the person's log, under the item's record key.
#[cfg(desktop)]
fn copy_change(
    person: heem_protocol::ids::PersonId,
    item_id: &ClipboardItemId,
    copied: &heem_protocol::clipboard::ClipboardCopied,
) -> Result<Change, heem_core::ports::PortError> {
    let data = serde_json::to_value(copied)
        .map_err(|error| heem_core::ports::PortError::other(format!("clipboard event: {error}")))?;
    Ok(Change {
        change: ChangeId(format!("clipboard-{}", uuid::Uuid::new_v4())),
        log: LogId::Person(person),
        record_key: Some(heem_core::clipboard::clipboard_record_key(item_id)),
        based_on: None,
        creates_record: false,
        kind: CLIPBOARD_COPIED.to_owned(),
        data,
    })
}

#[cfg(all(test, desktop))]
mod tests {
    use super::*;
    use heem_protocol::ids::PersonId;

    struct FakeSources {
        password_manager: bool,
    }

    impl CopySources for FakeSources {
        fn copied_by_password_manager(&self) -> bool {
            self.password_manager
        }

        fn active_application_name(&self) -> Option<String> {
            Some("Firefox".to_owned())
        }
    }

    fn signed_in_store() -> (tempfile::TempDir, Arc<DeviceStore>) {
        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(directory.path().join("device.db")).unwrap());
        store
            .keep_signed_in_device(&DeviceId("d1".to_owned()), 1)
            .unwrap();
        store
            .keep_signed_in_person(Some(&PersonId("p1".to_owned())))
            .unwrap();
        (directory, store)
    }

    fn queued(store: &DeviceStore) -> Vec<Change> {
        use heem_core::ports::storage::OutboxStore;
        futures::executor::block_on(store.waiting()).unwrap()
    }

    fn text_copy(text: &str) -> SystemCopy {
        SystemCopy::Text {
            text: Some(text.to_owned()),
            html: None,
        }
    }

    #[test]
    fn a_password_manager_copy_is_kept_locally_and_not_queued() {
        let (_directory, store) = signed_in_store();
        let sources = FakeSources {
            password_manager: true,
        };
        keep_copy(
            &store,
            &text_copy("hunter2-secret"),
            &sources,
            SelectionOwner::NotTracked,
            1000,
        )
        .unwrap();
        assert!(queued(&store).is_empty());
        let rows = store.clipboard_rows(None, 10).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].item.from_password_manager);
        assert!(rows[0].local_only);
        assert_eq!(rows[0].item.plain_text, "hunter2-secret");
    }

    #[test]
    fn a_copied_login_code_is_on_the_clipboard_and_in_no_history() {
        use heem_core::clipboard::memory::MemorySystemClipboard;
        use heem_protocol::clipboard::{ClipboardDeviceSecretWritten, ClipboardDeviceWriteSecret};
        use heem_protocol::{Envelope, Message, MessageId};

        let (_directory, store) = signed_in_store();
        let sync = heem_core::sync::SyncClient::new(store.sync_stores());
        let clipboard = MemorySystemClipboard::default();
        let offline: ConnectionSource = Arc::new(|| None);
        // The Copy code button, once the server gave the code.
        let touch = ClipboardDeviceWriteSecret {
            plain_text: "482913".to_owned(),
        };
        let answered = futures::executor::block_on(crate::device_clipboard::answer_with(
            &store,
            &sync,
            &offline,
            &clipboard,
            &crate::device_clipboard::SystemOpener,
            None,
            &Envelope::new(MessageId(1), &touch).unwrap(),
        ))
        .unwrap()
        .unwrap()
        .unwrap();
        assert_eq!(answered.kind, ClipboardDeviceSecretWritten::TYPE);
        assert_eq!(clipboard.written(), Some(("482913".to_owned(), None)));

        // Two codes copied in a row: a read of the first, taken before the second
        // write, still says it is the app's own secret.
        let mut secrets = SecretTexts(Vec::new());
        secrets.written("482913");
        assert!(secrets.read(Some("482913")));
        secrets.written("117730");
        assert!(secrets.read(Some("117730")));
        let sources = FakeSources {
            password_manager: false,
        };
        keep_copy(
            &store,
            &SystemCopy::Secret,
            &sources,
            SelectionOwner::NotTracked,
            1000,
        )
        .unwrap();
        assert!(store.clipboard_rows(None, 10).unwrap().is_empty());
        assert!(queued(&store).is_empty());

        // Once other text was read, the person's own copy of a code counts again.
        assert!(!secrets.read(Some("a note")));
        assert!(!secrets.read(Some("482913")));

        // A plain-text copy on Windows: the HTML read's `Unknown` is no HTML,
        // so the text is recorded. A busy clipboard still records nothing, so
        // the marks stay.
        let unknown = || {
            Err::<String, _>(arboard::Error::Unknown {
                description: "failed to read clipboard string".to_owned(),
            })
        };
        assert_eq!(found(unknown(), true), Some(None));
        assert_eq!(found(unknown(), false), None);
        assert_eq!(
            found(Err::<String, _>(arboard::Error::ClipboardOccupied), true),
            None
        );
        assert_eq!(
            found(Err::<String, _>(arboard::Error::ContentNotAvailable), false),
            Some(None)
        );
    }

    #[test]
    fn an_answer_of_another_kind_is_missing_only_besides_the_text() {
        let another_kind = || {
            Err::<String, _>(arboard::Error::Unknown {
                description: ANSWERED_WITH_ANOTHER_KIND.to_owned(),
            })
        };
        // An `xclip` copy: no file list and no HTML, so its text is kept. The
        // text read stays strict.
        assert_eq!(found_besides_text(another_kind(), false), Some(None));
        assert_eq!(found(another_kind(), false), None);
        // A busy clipboard, or another failure, is tried again at the next poll.
        let busy = Err::<String, _>(arboard::Error::ClipboardOccupied);
        assert_eq!(found_besides_text(busy, false), None);
        let failed = Err::<String, _>(arboard::Error::Unknown {
            description: "connection reset".to_owned(),
        });
        assert_eq!(found_besides_text(failed, false), None);
    }

    #[test]
    fn a_password_manager_copy_is_queued_when_the_device_setting_is_on() {
        use heem_core::ports::storage::SavedEventStore;
        let (_directory, store) = signed_in_store();
        let changed = heem_core::settings::SettingChanged {
            owner: heem_core::settings::SettingOwner::Device(DeviceId("d1".to_owned())),
            setting_key: "sync_password_manager_copies".to_owned(),
            value: serde_json::json!(true),
        };
        futures::executor::block_on(store.save(
            &LogId::Household,
            vec![heem_protocol::sync::LogEvent {
                seq: heem_protocol::ids::Seq(1),
                kind: heem_core::settings::SETTING_CHANGED.to_owned(),
                record_key: None,
                by: None,
                at: Timestamp(1),
                data: serde_json::to_value(changed).unwrap(),
            }],
        ))
        .unwrap();
        let sources = FakeSources {
            password_manager: true,
        };
        keep_copy(
            &store,
            &text_copy("hunter2-secret"),
            &sources,
            SelectionOwner::NotTracked,
            1000,
        )
        .unwrap();
        assert_eq!(queued(&store).len(), 1);
    }

    #[test]
    fn a_capture_records_the_source_application() {
        let (_directory, store) = signed_in_store();
        let sources = FakeSources {
            password_manager: false,
        };
        keep_copy(
            &store,
            &text_copy("plain words"),
            &sources,
            SelectionOwner::NotTracked,
            1000,
        )
        .unwrap();
        let waiting = queued(&store);
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].data["source_app_name"], "Firefox");
        assert_eq!(waiting[0].data["from_password_manager"], false);
        let rows = store.clipboard_rows(None, 10).unwrap();
        assert_eq!(rows[0].item.source_app_name.as_deref(), Some("Firefox"));
    }

    #[test]
    fn content_over_the_limit_keeps_its_bytes_here_and_is_not_queued() {
        let (_directory, store) = signed_in_store();
        let sources = FakeSources {
            password_manager: false,
        };
        // A 2x2 image whose PNG is over a limit of 10 bytes.
        let image = SystemCopy::Image {
            width: 2,
            height: 2,
            rgba: vec![7; 16],
        };
        keep_copy(&store, &image, &sources, SelectionOwner::NotTracked, 10).unwrap();
        assert!(queued(&store).is_empty());
        let rows = store.clipboard_rows(None, 10).unwrap();
        assert_eq!(rows.len(), 1);
        let content = rows[0].item.content.as_ref().unwrap();
        let path = store
            .clipboard_content_path(content.local_file_name.as_deref().unwrap())
            .unwrap();
        assert_eq!(std::fs::metadata(path).unwrap().len(), content.size_bytes);
        assert!(store.pending_clipboard_uploads("d1").unwrap().is_empty());
    }

    #[test]
    fn a_huge_copy_is_not_queued_for_sync() {
        let id = ClipboardItemId("big".to_owned());
        let huge = "x".repeat(MAX_SYNCED_COPY_BYTES);
        let copied = heem_core::clipboard::copied_event(
            id.clone(),
            Some(&huge),
            None,
            None,
            DeviceId("d1".to_owned()),
            Timestamp(5),
            false,
        );
        let change = copy_change(PersonId("p1".to_owned()), &id, &copied).unwrap();
        assert!(too_large_to_sync(&change));
    }

    #[test]
    fn a_captured_copy_is_queued_under_the_clipboard_record_key() {
        let id = ClipboardItemId("item-1".to_owned());
        let copied = heem_core::clipboard::copied_event(
            id.clone(),
            Some("hello"),
            None,
            None,
            DeviceId("d1".to_owned()),
            Timestamp(5),
            false,
        );
        let change = copy_change(PersonId("p1".to_owned()), &id, &copied).unwrap();
        assert_eq!(
            change.record_key,
            Some(heem_core::clipboard::clipboard_record_key(&id))
        );
        assert_eq!(change.kind, CLIPBOARD_COPIED);
    }
}

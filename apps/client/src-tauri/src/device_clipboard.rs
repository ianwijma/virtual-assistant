//! The device's copy of the clipboard history: the saved `clipboard.*` events of
//! the person's log are folded into the `device_clipboard_*` tables, read back for
//! the launcher, and put on the system clipboard on a paste. The fold, the read and
//! the paste are the core's (`heem_core::clipboard::device`); this file is the
//! SQLite store and the system clipboard they run on.
//!
//! The fold takes only the events after each log's applied position, in one
//! transaction with the new position, so it is safe to run again at any time.

use heem_bridge::relay::DeviceCopyReply;
use heem_core::clipboard::device::{self, DeviceClipboardHistory, SystemClipboard};
use heem_core::ports::PortError;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::sync::SyncClient;
use heem_protocol::clipboard::{
    CLIPBOARD_DELETED, CLIPBOARD_EVENT_PREFIX, CLIPBOARD_PINNED, CLIPBOARD_SENT, ClipboardContent,
    ClipboardCopied, ClipboardDeleted, ClipboardDeviceActionDone, ClipboardDeviceDelete,
    ClipboardDeviceHistoryRead, ClipboardDeviceOpen, ClipboardDevicePaste, ClipboardDevicePasted,
    ClipboardDevicePin, ClipboardDevicePreview, ClipboardDevicePreviewRead, ClipboardDeviceSave,
    ClipboardDeviceSaved, ClipboardDeviceSecretWritten, ClipboardDeviceSend,
    ClipboardDeviceWriteSecret, ClipboardHistoryLimit, ClipboardItemId, ClipboardItemSummary,
    ClipboardPinned, ClipboardSent,
};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, Seq, Timestamp};
use heem_protocol::sync::Change;
use heem_protocol::{Envelope, sync::LogEvent};

use crate::figures::ConnectionSource;
use crate::storage::DeviceStore;
use crate::storage::clipboard::{
    ClipboardEffect, StoredClipboardContent, StoredClipboardItem, StoredClipboardRow,
};

/// The item as the device keeps it.
pub fn stored_item(copied: &ClipboardCopied) -> StoredClipboardItem {
    StoredClipboardItem {
        clipboard_item_id: copied.clipboard_item_id.0.clone(),
        content_kind: copied.content_kind.clone(),
        plain_text: copied.plain_text.clone(),
        cleaned_html: copied.cleaned_html.clone(),
        source_app_name: copied.source_app_name.clone(),
        source_device_id: copied.source_device_id.0.clone(),
        copied_at_ms: copied.copied_at.0,
        from_password_manager: copied.from_password_manager,
        arrived_at_ms: None,
        content: copied
            .content
            .as_ref()
            .map(|content| StoredClipboardContent {
                media_type: content.media_type.clone(),
                file_name: content.file_name.clone(),
                size_bytes: content.size_bytes,
                content_sha256: content.content_sha256.clone(),
                local_file_name: None,
                uploaded_at_ms: None,
            }),
    }
}

fn summary(row: StoredClipboardRow) -> ClipboardItemSummary {
    let StoredClipboardRow {
        item,
        pinned,
        local_only,
    } = row;
    let content_on_device = item
        .content
        .as_ref()
        .is_some_and(|content| content.local_file_name.is_some());
    ClipboardItemSummary {
        clipboard_item_id: ClipboardItemId(item.clipboard_item_id),
        content_kind: item.content_kind,
        plain_text: item.plain_text,
        content: item.content.map(|content| ClipboardContent {
            media_type: content.media_type,
            file_name: content.file_name,
            size_bytes: content.size_bytes,
            content_sha256: content.content_sha256,
        }),
        content_on_device,
        arrived_at: item.arrived_at_ms.map(Timestamp),
        cleaned_html: item.cleaned_html,
        source_app_name: item.source_app_name,
        source_device_id: DeviceId(item.source_device_id),
        copied_at: Timestamp(item.copied_at_ms),
        pinned,
        from_password_manager: item.from_password_manager,
        local_only,
    }
}

impl DeviceClipboardHistory for DeviceStore {
    fn upsert_copied(&self, copied: &ClipboardCopied) -> Result<(), PortError> {
        self.insert_clipboard_item(&stored_item(copied))
    }

    fn set_pinned(
        &self,
        clipboard_item_id: &ClipboardItemId,
        pinned: bool,
        at: Timestamp,
    ) -> Result<(), PortError> {
        self.set_clipboard_pin(&clipboard_item_id.0, pinned, at.0)
    }

    fn delete(&self, clipboard_item_id: &ClipboardItemId) -> Result<(), PortError> {
        self.delete_clipboard_item(&clipboard_item_id.0)
    }

    fn mark_arrived(
        &self,
        clipboard_item_id: &ClipboardItemId,
        at: Timestamp,
    ) -> Result<(), PortError> {
        self.mark_clipboard_arrived(&clipboard_item_id.0, at.0)
    }

    fn set_history_limit(&self, history_limit: ClipboardHistoryLimit) -> Result<(), PortError> {
        self.set_clipboard_history_limit(history_limit)
    }

    fn list(
        &self,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ClipboardItemSummary>, PortError> {
        Ok(self
            .clipboard_rows(query, limit)?
            .into_iter()
            .map(summary)
            .collect())
    }

    fn get(
        &self,
        clipboard_item_id: &ClipboardItemId,
    ) -> Result<Option<ClipboardItemSummary>, PortError> {
        Ok(self.clipboard_item(&clipboard_item_id.0)?.map(summary))
    }
}

/// The operating system's clipboard, written through arboard.
pub struct ArboardClipboard;

impl SystemClipboard for ArboardClipboard {
    fn write(&self, plain_text: &str, html: Option<&str>) -> Result<(), PortError> {
        crate::clipboard_watch::write_to_system(plain_text, html).map_err(PortError::other)
    }

    fn write_image(&self, png_bytes: &[u8]) -> Result<(), PortError> {
        crate::clipboard_watch::write_image_to_system(png_bytes).map_err(PortError::other)
    }

    fn write_files(&self, paths: &[std::path::PathBuf]) -> Result<(), PortError> {
        crate::clipboard_watch::write_files_to_system(paths).map_err(PortError::other)
    }

    fn write_secret(&self, plain_text: &str) -> Result<(), PortError> {
        crate::clipboard_watch::write_secret_to_system(plain_text).map_err(PortError::other)
    }
}

/// Opens a link, an image or a file in the application the person has for it.
pub trait Opener {
    /// Open `target`: an address or the path of a file.
    fn open(&self, target: &std::ffi::OsStr) -> Result<(), PortError>;
}

/// The operating system's opener: `xdg-open` and its like.
pub struct SystemOpener;

impl Opener for SystemOpener {
    fn open(&self, target: &std::ffi::OsStr) -> Result<(), PortError> {
        // The opener may run a long while; reap it without holding the answer.
        reap(Self::start(target)?);
        Ok(())
    }
}

fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

impl SystemOpener {
    /// As [`Opener::open`], but the opener gets a moment to fail, such as when there is
    /// no browser. One that still runs after that has opened something. Waits up to two
    /// seconds, so not for the main thread.
    #[cfg(desktop)]
    pub fn open_and_watch(&self, target: &std::ffi::OsStr) -> Result<(), PortError> {
        watch(Self::start(target)?, std::time::Duration::from_secs(2))
    }

    fn start(target: &std::ffi::OsStr) -> Result<std::process::Child, PortError> {
        let program = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(target_os = "windows") {
            "explorer"
        } else {
            "xdg-open"
        };
        crate::child_environment::command(program)
            .arg(target)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|error| PortError::other(format!("could not open: {error}")))
    }
}

/// An error when `child` ends with a failure within `time`.
#[cfg(desktop)]
fn watch(mut child: std::process::Child, time: std::time::Duration) -> Result<(), PortError> {
    let until = std::time::Instant::now() + time;
    while std::time::Instant::now() < until {
        match child.try_wait() {
            // Windows' own opener ends with a failure also when it opened the page.
            Ok(Some(status)) if status.success() || cfg!(target_os = "windows") => return Ok(()),
            Ok(Some(status)) => {
                return Err(PortError::other(format!("the opener failed: {status}")));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(error) => return Err(PortError::other(format!("could not open: {error}"))),
        }
    }
    reap(child);
    Ok(())
}

/// The person's Downloads folder: `XDG_DOWNLOAD_DIR` of the environment or of
/// `user-dirs.dirs`, else `Downloads` in the home folder.
pub fn download_folder() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let absolute = |path: PathBuf| path.is_absolute().then_some(path);
    if let Some(folder) = std::env::var_os("XDG_DOWNLOAD_DIR")
        .map(PathBuf::from)
        .and_then(absolute)
    {
        return Some(folder);
    }
    let configured = home
        .as_ref()
        .and_then(|home| std::fs::read_to_string(home.join(".config/user-dirs.dirs")).ok())
        .and_then(|text| {
            let line = text
                .lines()
                .find(|line| line.trim_start().starts_with("XDG_DOWNLOAD_DIR="))?;
            let value = line.split_once('=')?.1.trim().trim_matches('"');
            let home = home.as_ref()?;
            absolute(match value.strip_prefix("$HOME") {
                Some(rest) => PathBuf::from(format!("{}{rest}", home.display())),
                None => PathBuf::from(value),
            })
        });
    configured.or_else(|| home.map(|home| home.join("Downloads")))
}

/// What a pick of an image or file item left: the image's bytes, or the file's path.
enum Picked {
    Image(Vec<u8>),
    File(std::path::PathBuf),
}

/// A system clipboard that keeps what is written to it, so the bytes of an item are
/// fetched the way a paste fetches them without touching the real clipboard.
struct PickedContent(std::sync::Mutex<Option<Picked>>);

impl SystemClipboard for PickedContent {
    fn write(&self, _plain_text: &str, _html: Option<&str>) -> Result<(), PortError> {
        Ok(())
    }

    fn write_image(&self, png_bytes: &[u8]) -> Result<(), PortError> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Picked::Image(png_bytes.to_vec()));
        Ok(())
    }

    fn write_files(&self, paths: &[std::path::PathBuf]) -> Result<(), PortError> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) =
            paths.first().cloned().map(Picked::File);
        Ok(())
    }
}

/// The bytes or the file of an image or file item, fetched when they are not here.
async fn picked_content(
    store: &DeviceStore,
    connection: &ConnectionSource,
    row: &crate::storage::clipboard::StoredClipboardRow,
) -> Result<Picked, PortError> {
    let capture = PickedContent(std::sync::Mutex::new(None));
    crate::clipboard_contents::paste(store, connection, &capture, row).await?;
    capture
        .0
        .into_inner()
        .unwrap_or_else(|e| e.into_inner())
        .ok_or_else(|| PortError::other("clipboard item has no content"))
}

/// The file extension of an image's media type.
fn image_extension(media_type: &str) -> &'static str {
    match media_type {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        _ => "png",
    }
}

/// A file in the contents folder's `opened-files`, named for what it is, so the
/// opening application and the Downloads folder see a real name and extension.
fn named_file(
    store: &DeviceStore,
    row: &crate::storage::clipboard::StoredClipboardRow,
    picked: Picked,
) -> Result<std::path::PathBuf, PortError> {
    let io_error = |error: std::io::Error| PortError::other(format!("clipboard file: {error}"));
    match picked {
        Picked::File(path) => Ok(path),
        Picked::Image(content_bytes) => {
            let media_type = row
                .item
                .content
                .as_ref()
                .map_or("image/png", |content| content.media_type.as_str());
            let folder = store
                .clipboard_content_path(&row.item.clipboard_item_id)
                .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
                .ok_or_else(|| PortError::other("clipboard content was not kept"))?
                .join("opened-files")
                .join(&row.item.clipboard_item_id);
            crate::storage::clipboard::create_private_dir_all(&folder).map_err(io_error)?;
            let path = folder.join(format!("Image.{}", image_extension(media_type)));
            crate::storage::clipboard::write_private_file(
                &path,
                &mut std::io::Cursor::new(content_bytes),
            )
            .map_err(io_error)?;
            Ok(path)
        }
    }
}

/// Create `name`, or `name (2)`, `name (3)` and so on, in `folder`: the first that
/// does not exist. `create_new` refuses an existing path and a symlink, so two
/// saves never share a name and nothing is written through a link.
fn create_free_file(
    folder: &std::path::Path,
    name: &std::ffi::OsStr,
) -> std::io::Result<(std::fs::File, std::path::PathBuf)> {
    let path = std::path::Path::new(name);
    let stem = path.file_stem().unwrap_or(name).to_string_lossy();
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let mut candidate = folder.join(name);
    for number in 2.. {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((file, candidate)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                candidate = folder.join(format!("{stem} ({number}){extension}"));
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("the numbers do not run out")
}

fn now() -> Timestamp {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    Timestamp(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

/// Queue a change in the person's log for an item and apply what it does here.
/// False when the item stays on this device and nothing was queued.
fn queue_action<T: serde::Serialize>(
    store: &DeviceStore,
    clipboard_item_id: &ClipboardItemId,
    kind: &str,
    payload: &T,
    effect: &ClipboardEffect,
) -> Result<bool, PortError> {
    // Read before the sign-in, so a sign-out in between makes the write do nothing.
    let generation = store.reset_generation();
    let person = store
        .signed_in_person()?
        .ok_or_else(|| PortError::other("not signed in"))?;
    let change = Change {
        change: ChangeId(format!("clipboard-{}", uuid::Uuid::new_v4())),
        log: LogId::Person(person),
        record_key: Some(heem_core::clipboard::clipboard_record_key(
            clipboard_item_id,
        )),
        based_on: None,
        creates_record: false,
        kind: kind.to_owned(),
        data: serde_json::to_value(payload)
            .map_err(|error| PortError::other(format!("clipboard event: {error}")))?,
    };
    store.capture_clipboard_action(generation, effect, &change, &clipboard_item_id.0)
}

fn done(clipboard_item_id: &ClipboardItemId, action_name: &str) -> Option<DeviceCopyReply> {
    DeviceCopyReply::of(&ClipboardDeviceActionDone {
        clipboard_item_id: clipboard_item_id.clone(),
        action_name: action_name.to_owned(),
    })
}

/// A link: one word that starts with http:// or https://.
fn link_of(plain_text: &str) -> Option<&str> {
    let text = plain_text.trim();
    ((text.starts_with("http://") || text.starts_with("https://"))
        && !text.contains(char::is_whitespace))
    .then_some(text)
}

/// The launcher's actions on an item: pin, delete, send, open, save and the preview.
/// `None`: not one of them.
async fn act<O: Opener>(
    store: &DeviceStore,
    connection: &ConnectionSource,
    opener: &O,
    downloads: Option<&std::path::Path>,
    message: &Envelope,
) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
    if let Some(Ok(request)) = message.decode::<ClipboardDevicePin>() {
        let effect = if request.pinned {
            ClipboardEffect::Pin {
                pinned_at_ms: now().0,
            }
        } else {
            ClipboardEffect::Unpin
        };
        let payload = ClipboardPinned {
            clipboard_item_id: request.clipboard_item_id.clone(),
            pinned: request.pinned,
        };
        return Some(
            queue_action(
                store,
                &request.clipboard_item_id,
                CLIPBOARD_PINNED,
                &payload,
                &effect,
            )
            .map(|_| done(&request.clipboard_item_id, "pin")),
        );
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceDelete>() {
        let payload = ClipboardDeleted {
            clipboard_item_id: request.clipboard_item_id.clone(),
        };
        return Some(
            queue_action(
                store,
                &request.clipboard_item_id,
                CLIPBOARD_DELETED,
                &payload,
                &ClipboardEffect::Delete,
            )
            .map(|_| done(&request.clipboard_item_id, "delete")),
        );
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceSend>() {
        let payload = ClipboardSent {
            clipboard_item_id: request.clipboard_item_id.clone(),
            to_device_id: request.to_device_id.clone(),
            // The server fills in the sending device.
            sending_device_id: None,
            sent_at: now(),
        };
        let sent = queue_action(
            store,
            &request.clipboard_item_id,
            CLIPBOARD_SENT,
            &payload,
            &ClipboardEffect::Nothing,
        );
        return Some(match sent {
            Ok(true) => Ok(done(&request.clipboard_item_id, "send")),
            Ok(false) => Err(PortError::other("this item stays on this device")),
            Err(error) => Err(error),
        });
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceOpen>() {
        return Some(
            open_item(store, connection, opener, &request.clipboard_item_id)
                .await
                .map(|()| done(&request.clipboard_item_id, "open")),
        );
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceSave>() {
        return Some(
            save_item(store, connection, downloads, &request.clipboard_item_id)
                .await
                .map(|saved_path| {
                    DeviceCopyReply::of(&ClipboardDeviceSaved {
                        clipboard_item_id: request.clipboard_item_id.clone(),
                        saved_path,
                    })
                }),
        );
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDevicePreviewRead>() {
        return Some(
            preview_item(store, connection, &request.clipboard_item_id)
                .await
                .map(|image_data_url| {
                    DeviceCopyReply::of(&ClipboardDevicePreview {
                        clipboard_item_id: request.clipboard_item_id.clone(),
                        image_data_url,
                    })
                }),
        );
    }
    None
}

fn row_of(
    store: &DeviceStore,
    clipboard_item_id: &ClipboardItemId,
) -> Result<crate::storage::clipboard::StoredClipboardRow, PortError> {
    store
        .clipboard_item(&clipboard_item_id.0)?
        .ok_or_else(|| PortError::other("clipboard item not found"))
}

/// A link opens in the browser; an image or file opens in its default application.
async fn open_item<O: Opener>(
    store: &DeviceStore,
    connection: &ConnectionSource,
    opener: &O,
    clipboard_item_id: &ClipboardItemId,
) -> Result<(), PortError> {
    let generation = store.reset_generation();
    let row = row_of(store, clipboard_item_id)?;
    if row.item.content.is_none() {
        let link = link_of(&row.item.plain_text)
            .ok_or_else(|| PortError::other("this item is not a link"))?;
        return opener.open(std::ffi::OsStr::new(link));
    }
    let picked = picked_content(store, connection, &row).await?;
    let path = named_file(store, &row, picked)?;
    // Home may have removed the device while it was fetched.
    store.may_still_hand_out(generation)?;
    opener.open(path.as_os_str())
}

/// Write an image or file item to the Downloads folder. Answers where it went.
async fn save_item(
    store: &DeviceStore,
    connection: &ConnectionSource,
    downloads: Option<&std::path::Path>,
    clipboard_item_id: &ClipboardItemId,
) -> Result<String, PortError> {
    let generation = store.reset_generation();
    let row = row_of(store, clipboard_item_id)?;
    if row.item.content.is_none() {
        return Err(PortError::other("only an image or a file can be saved"));
    }
    let folder = downloads.ok_or_else(|| PortError::other("no Downloads folder"))?;
    let picked = picked_content(store, connection, &row).await?;
    let source = named_file(store, &row, picked)?;
    let name = source
        .file_name()
        .ok_or_else(|| PortError::other("clipboard file has no name"))?;
    // Home may have removed the device while it was fetched.
    store.may_still_hand_out(generation)?;
    std::fs::create_dir_all(folder)
        .map_err(|error| PortError::other(format!("Downloads folder: {error}")))?;
    let downloads_error =
        |error: std::io::Error| PortError::other(format!("Downloads folder: {error}"));
    let (mut file, target) = create_free_file(folder, name).map_err(downloads_error)?;
    let copied = std::fs::File::open(&source)
        .and_then(|mut source_file| std::io::copy(&mut source_file, &mut file));
    if let Err(error) = copied {
        let _ = std::fs::remove_file(&target);
        return Err(downloads_error(error));
    }
    Ok(target.to_string_lossy().into_owned())
}

/// The biggest image the preview sends to the page.
const MAX_PREVIEW_BYTES: usize = 8_000_000;

/// An image item as a data URL. `None` for anything else, or for a very big image.
async fn preview_item(
    store: &DeviceStore,
    connection: &ConnectionSource,
    clipboard_item_id: &ClipboardItemId,
) -> Result<Option<String>, PortError> {
    use base64::Engine as _;
    let row = row_of(store, clipboard_item_id)?;
    let Some(content) = &row.item.content else {
        return Ok(None);
    };
    if row.item.content_kind != "image" || !content.media_type.starts_with("image/") {
        return Ok(None);
    }
    let Picked::Image(content_bytes) = picked_content(store, connection, &row).await? else {
        return Ok(None);
    };
    if content_bytes.len() > MAX_PREVIEW_BYTES {
        return Ok(None);
    }
    Ok(Some(format!(
        "data:{};base64,{}",
        content.media_type,
        base64::engine::general_purpose::STANDARD.encode(content_bytes)
    )))
}

/// Take the saved clipboard events of the person's log that come after the
/// applied position into the tables. Each log's batch is written in one
/// transaction with its new position, only when no reset happened since the
/// start. True when a clipboard event was folded.
pub async fn fold_saved(store: &DeviceStore, sync: &SyncClient) -> Result<bool, PortError> {
    let generation = store.reset_generation();
    let own_device = store.signed_in_generation()?.map(|kept| kept.device);
    let mut folded = false;
    for position in ReadPositionStore::all(store).await? {
        // The person's log holds the copies; the household's holds the history limit.
        if !matches!(position.log, LogId::Person(_) | LogId::Household) {
            continue;
        }
        let applied = store
            .clipboard_applied_seq(&position.log)?
            .unwrap_or(Seq(0));
        let events = sync.events(&position.log, applied).await?;
        let Some(last) = events.iter().map(|event| event.seq).max() else {
            continue;
        };
        let clipboard_events: Vec<LogEvent> = events
            .into_iter()
            .filter(|event| event.kind.starts_with(CLIPBOARD_EVENT_PREFIX))
            .collect();
        let written = store.apply_clipboard_events(
            generation,
            &position.log,
            &clipboard_events,
            own_device.as_ref(),
            last,
        )?;
        if !written {
            return Ok(false);
        }
        folded |= !clipboard_events.is_empty();
    }
    Ok(folded)
}

/// Answer the page's clipboard messages. `None`: not a clipboard message.
pub async fn answer(
    store: &DeviceStore,
    sync: &SyncClient,
    connection: &ConnectionSource,
    message: &Envelope,
) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
    answer_with(
        store,
        sync,
        connection,
        &ArboardClipboard,
        &SystemOpener,
        download_folder().as_deref(),
        message,
    )
    .await
}

/// Put an item on the system clipboard. An image or file item has its bytes
/// fetched first when they are not on this device.
async fn paste_item<C: SystemClipboard + Sync>(
    store: &DeviceStore,
    connection: &ConnectionSource,
    system_clipboard: &C,
    request: &ClipboardDevicePaste,
) -> Result<ClipboardDevicePasted, PortError> {
    let row = store
        .clipboard_item(&request.clipboard_item_id.0)?
        .ok_or_else(|| PortError::other("clipboard item not found"))?;
    if row.item.content.is_none() {
        if request.plain_text_only {
            system_clipboard.write(&row.item.plain_text, None)?;
            return Ok(ClipboardDevicePasted {
                clipboard_item_id: request.clipboard_item_id.clone(),
            });
        }
        return device::paste(store, system_clipboard, request);
    }
    crate::clipboard_contents::paste(store, connection, system_clipboard, &row).await?;
    Ok(ClipboardDevicePasted {
        clipboard_item_id: request.clipboard_item_id.clone(),
    })
}

/// `answer` with the system clipboard it writes to.
pub(crate) async fn answer_with<C: SystemClipboard + Sync, O: Opener>(
    store: &DeviceStore,
    sync: &SyncClient,
    connection: &ConnectionSource,
    system_clipboard: &C,
    opener: &O,
    downloads: Option<&std::path::Path>,
    message: &Envelope,
) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceHistoryRead>() {
        // Events saved by an earlier run are folded in before the read.
        let history = fold_saved(store, sync)
            .await
            .and_then(|_| device::read(store, &request));
        return Some(history.map(|history| DeviceCopyReply::of(&history)));
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDevicePaste>() {
        let pasted = paste_item(store, connection, system_clipboard, &request).await;
        return Some(pasted.map(|pasted| DeviceCopyReply::of(&pasted)));
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceWriteSecret>() {
        // The write marks it for the watcher, which never takes it as a copy.
        let written = system_clipboard.write_secret(&request.plain_text);
        return Some(written.map(|()| DeviceCopyReply::of(&ClipboardDeviceSecretWritten {})));
    }
    act(store, connection, opener, downloads, message).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(unix, desktop))]
    #[test]
    fn an_opener_that_fails_at_once_is_told_and_one_that_runs_on_is_not() {
        let start = |program: &str, argument: &str| {
            std::process::Command::new(program)
                .arg(argument)
                .spawn()
                .unwrap()
        };
        let moment = std::time::Duration::from_secs(2);
        assert!(watch(start("false", ""), moment).is_err());
        assert!(watch(start("true", ""), moment).is_ok());
        let short = std::time::Duration::from_millis(100);
        assert!(watch(start("sleep", "1"), short).is_ok());
    }

    use heem_protocol::clipboard::{
        CLIPBOARD_COPIED, CLIPBOARD_DELETED, CLIPBOARD_PINNED, ClipboardDeviceHistoryRead,
    };
    use serde_json::json;

    fn event(seq: u64, kind: &str, data: serde_json::Value) -> LogEvent {
        LogEvent {
            seq: Seq(seq),
            kind: kind.to_owned(),
            record_key: None,
            by: None,
            at: Timestamp(1_000 + i64::try_from(seq).unwrap()),
            data,
        }
    }

    fn copied(id: &str, text: &str, at: i64) -> serde_json::Value {
        serde_json::to_value(ClipboardCopied {
            clipboard_item_id: ClipboardItemId(id.to_owned()),
            content_kind: "text".to_owned(),
            plain_text: text.to_owned(),
            content: None,
            cleaned_html: None,
            source_app_name: None,
            source_device_id: DeviceId("d1".to_owned()),
            copied_at: Timestamp(at),
            from_password_manager: false,
        })
        .unwrap()
    }

    struct FakeSystemClipboard(std::sync::Mutex<Option<String>>);

    impl SystemClipboard for FakeSystemClipboard {
        fn write(&self, plain_text: &str, _html: Option<&str>) -> Result<(), PortError> {
            *self.0.lock().unwrap() = Some(plain_text.to_owned());
            Ok(())
        }

        fn write_image(&self, _png_bytes: &[u8]) -> Result<(), PortError> {
            Ok(())
        }

        fn write_files(&self, _paths: &[std::path::PathBuf]) -> Result<(), PortError> {
            Ok(())
        }
    }

    /// Opens nothing.
    struct NoOpener;

    impl Opener for NoOpener {
        fn open(&self, _target: &std::ffi::OsStr) -> Result<(), PortError> {
            Ok(())
        }
    }

    /// No connection: nothing is fetched from the server.
    fn offline() -> ConnectionSource {
        std::sync::Arc::new(|| None)
    }

    #[test]
    fn the_launcher_reads_the_history_and_pastes_from_it() {
        use heem_protocol::Message;
        use heem_protocol::MessageId;
        use heem_protocol::clipboard::{
            CLIPBOARD_COPIED, ClipboardDeviceHistory, ClipboardDevicePasted,
        };
        use heem_protocol::ids::PersonId;
        use heem_protocol::sync::Events;
        use std::sync::Arc;

        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(directory.path().join("device.db")).unwrap());
        let sync = SyncClient::new(store.sync_stores());
        let fake = FakeSystemClipboard(std::sync::Mutex::new(None));
        // The sync client holds the person's saved event, as after a connection.
        futures::executor::block_on(sync.on_events(Events {
            log: LogId::Person(PersonId("p1".to_owned())),
            events: vec![event(
                1,
                CLIPBOARD_COPIED,
                copied("a", "the grocery code 8812", 10),
            )],
        }))
        .unwrap();

        let read = ClipboardDeviceHistoryRead {
            query: None,
            limit: 10,
        };
        let answered = futures::executor::block_on(answer_with(
            &store,
            &sync,
            &offline(),
            &fake,
            &NoOpener,
            None,
            &Envelope::new(MessageId(1), &read).unwrap(),
        ))
        .unwrap()
        .unwrap()
        .unwrap();
        let history: ClipboardDeviceHistory = serde_json::from_value(answered.body).unwrap();
        assert_eq!(history.clipboard_items.len(), 1);
        assert_eq!(
            history.clipboard_items[0].plain_text,
            "the grocery code 8812"
        );

        let paste = ClipboardDevicePaste {
            clipboard_item_id: ClipboardItemId("a".to_owned()),
            plain_text_only: false,
        };
        let pasted = futures::executor::block_on(answer_with(
            &store,
            &sync,
            &offline(),
            &fake,
            &NoOpener,
            None,
            &Envelope::new(MessageId(2), &paste).unwrap(),
        ))
        .unwrap()
        .unwrap()
        .unwrap();
        assert_eq!(pasted.kind, ClipboardDevicePasted::TYPE);
        assert_eq!(
            fake.0.lock().unwrap().as_deref(),
            Some("the grocery code 8812")
        );
        // A second read finds the events already applied.
        assert_eq!(
            store
                .clipboard_applied_seq(&LogId::Person(PersonId("p1".to_owned())))
                .unwrap(),
            Some(Seq(1))
        );
    }

    /// A device that joined the real test server and signed a person in.
    #[cfg(desktop)]
    async fn device(
        address: &str,
        key: &str,
        sink: &crate::discovery::joined::SmtpSink,
        name: &str,
        first: bool,
    ) -> (
        crate::discovery::joined::Ui,
        std::sync::Arc<DeviceStore>,
        heem_protocol::signin::Granted,
        tempfile::TempDir,
    ) {
        use crate::discovery::joined::Ui;
        use heem_protocol::signin::Granted;
        use std::sync::Arc;

        let dir = tempfile::tempdir().unwrap();
        let (core, store, _copy) =
            crate::relay_core_with_copy(dir.path(), crate::VoiceTaps::default()).unwrap();
        let mut ui = Ui::over(Arc::new(core));
        ui.connect(address, Some(key)).await;
        if first {
            let _: heem_protocol::setup::SetupSaved = ui
                .ask(
                    "setup.mail_account",
                    json!({
                        "host": "127.0.0.1", "port": sink.port, "security": "none",
                        "username": "", "password": "", "from_address": "heem@example.org",
                    }),
                )
                .await;
        }
        ui.sign_in(sink).await;
        let granted: Granted = ui
            .ask(
                "signin.register",
                json!({
                    "kind": "personal", "form": "desktop", "name": name,
                    "capabilities": { "screen": true, "text_input": true },
                }),
            )
            .await;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        store
            .keep_signed_in_device(&granted.device, i64::try_from(now.as_millis()).unwrap())
            .unwrap();
        (ui, store, granted, dir)
    }

    /// The connection of a device of the test server, as the app builds it.
    #[cfg(desktop)]
    fn connection_of(
        store: &std::sync::Arc<DeviceStore>,
        address: &str,
        key: &str,
    ) -> ConnectionSource {
        let store = store.clone();
        let server = crate::stored_server::StoredServer {
            address: address.to_owned(),
            pin: Some(key.to_owned()),
        };
        std::sync::Arc::new(move || {
            crate::figures::current_connection(&server, store.kept_now().ok().flatten())
        })
    }

    /// The whole chain: a phone's `clipboard.copied` goes through the real server
    /// to the desktop's saved events; the launcher reads it and pastes it.
    #[cfg(desktop)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_phone_copy_reaches_the_desktop_launcher_history_and_pastes() {
        use crate::discovery::joined::SmtpSink;
        use heem_protocol::Message;
        use heem_protocol::MessageId;
        use heem_protocol::clipboard::{ClipboardDeviceHistory, ClipboardDevicePasted};
        use heem_protocol::sync::Change;
        use heem_server::{ServerConfig, start};

        let data = tempfile::tempdir().unwrap();
        let mut config = ServerConfig::new(data.path());
        config.https_port = 0;
        config.http_port = 0;
        config.announce_on_mdns = false;
        let server = start(config).await.expect("the server starts");
        let sink = SmtpSink::start().await;
        let address = format!("127.0.0.1:{}", server.https_addr.port());
        let key = server.server_key_fingerprint.clone();

        let (_phone_ui, phone_store, phone, _phone_dir) =
            device(&address, &key, &sink, "Phone", true).await;
        let (_desk_ui, desk_store, _desk, _desk_dir) =
            device(&address, &key, &sink, "Desk", false).await;
        let person = phone
            .person
            .clone()
            .expect("a personal device has a person");

        // The phone queues its copy; its relay pushes the outbox.
        let item_id = ClipboardItemId("phone-1".to_owned());
        let copied = heem_core::clipboard::copied_event(
            item_id.clone(),
            Some("the grocery code 8812"),
            None,
            None,
            phone.device.clone(),
            Timestamp(10),
            false,
        );
        SyncClient::new(phone_store.sync_stores())
            .change(Change {
                change: heem_protocol::ids::ChangeId("clipboard-chain-1".to_owned()),
                log: LogId::Person(person),
                record_key: Some(heem_core::clipboard::clipboard_record_key(&item_id)),
                based_on: None,
                creates_record: false,
                kind: CLIPBOARD_COPIED.to_owned(),
                data: serde_json::to_value(&copied).unwrap(),
            })
            .await
            .unwrap();

        // The desktop's relay saves the events; the launcher reads them.
        let sync = SyncClient::new(desk_store.sync_stores());
        let fake = FakeSystemClipboard(std::sync::Mutex::new(None));
        let read = ClipboardDeviceHistoryRead {
            query: None,
            limit: 10,
        };
        let mut history = ClipboardDeviceHistory {
            clipboard_items: vec![],
        };
        for _ in 0..100 {
            let answered = answer_with(
                &desk_store,
                &sync,
                &offline(),
                &fake,
                &NoOpener,
                None,
                &Envelope::new(MessageId(1), &read).unwrap(),
            )
            .await
            .unwrap()
            .unwrap()
            .unwrap();
            history = serde_json::from_value(answered.body).unwrap();
            if !history.clipboard_items.is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert_eq!(history.clipboard_items.len(), 1);
        assert_eq!(
            history.clipboard_items[0].plain_text,
            "the grocery code 8812"
        );

        let paste = ClipboardDevicePaste {
            clipboard_item_id: item_id,
            plain_text_only: false,
        };
        let pasted = answer_with(
            &desk_store,
            &sync,
            &offline(),
            &fake,
            &NoOpener,
            None,
            &Envelope::new(MessageId(2), &paste).unwrap(),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        assert_eq!(pasted.kind, ClipboardDevicePasted::TYPE);
        assert_eq!(
            fake.0.lock().unwrap().as_deref(),
            Some("the grocery code 8812")
        );
    }

    /// The whole chain for a pin: the launcher's `clipboard.device_pin` is queued on
    /// the desktop, pushed to the real server, and the server's search shows it pinned.
    #[cfg(desktop)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_pin_from_the_launcher_reaches_the_server_search() {
        use crate::discovery::joined::SmtpSink;
        use heem_protocol::MessageId;
        use heem_protocol::clipboard::{
            ClipboardDeviceActionDone, ClipboardDeviceHistory, ClipboardDevicePin,
            ClipboardSearchResult,
        };
        use heem_protocol::sync::Change;
        use heem_server::{ServerConfig, start};

        let data = tempfile::tempdir().unwrap();
        let mut config = ServerConfig::new(data.path());
        config.https_port = 0;
        config.http_port = 0;
        config.announce_on_mdns = false;
        let server = start(config).await.expect("the server starts");
        let sink = SmtpSink::start().await;
        let address = format!("127.0.0.1:{}", server.https_addr.port());
        let key = server.server_key_fingerprint.clone();

        let (mut phone_ui, phone_store, phone, _phone_dir) =
            device(&address, &key, &sink, "Phone", true).await;
        let (_desk_ui, desk_store, _desk, _desk_dir) =
            device(&address, &key, &sink, "Desk", false).await;
        let person = phone
            .person
            .clone()
            .expect("a personal device has a person");

        let item_id = ClipboardItemId("phone-pin-1".to_owned());
        let copied = heem_core::clipboard::copied_event(
            item_id.clone(),
            Some("the grocery code 8812"),
            None,
            None,
            phone.device.clone(),
            Timestamp(10),
            false,
        );
        SyncClient::new(phone_store.sync_stores())
            .change(Change {
                change: heem_protocol::ids::ChangeId("clipboard-pin-chain-1".to_owned()),
                log: LogId::Person(person),
                record_key: Some(heem_core::clipboard::clipboard_record_key(&item_id)),
                based_on: None,
                creates_record: false,
                kind: CLIPBOARD_COPIED.to_owned(),
                data: serde_json::to_value(&copied).unwrap(),
            })
            .await
            .unwrap();

        // The desktop folds the copy into its history.
        let sync = SyncClient::new(desk_store.sync_stores());
        let fake = FakeSystemClipboard(std::sync::Mutex::new(None));
        let read = ClipboardDeviceHistoryRead {
            query: None,
            limit: 10,
        };
        let mut seen = false;
        for _ in 0..100 {
            let answered = answer_with(
                &desk_store,
                &sync,
                &offline(),
                &fake,
                &NoOpener,
                None,
                &Envelope::new(MessageId(1), &read).unwrap(),
            )
            .await
            .unwrap()
            .unwrap()
            .unwrap();
            let history: ClipboardDeviceHistory = serde_json::from_value(answered.body).unwrap();
            if !history.clipboard_items.is_empty() {
                seen = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(seen, "the desktop folded the copy");

        // The launcher pins it: the desktop answers, queues the change and applies it here.
        let pin = ClipboardDevicePin {
            clipboard_item_id: item_id.clone(),
            pinned: true,
        };
        let answered = answer_with(
            &desk_store,
            &sync,
            &offline(),
            &fake,
            &NoOpener,
            None,
            &Envelope::new(MessageId(2), &pin).unwrap(),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        let acted: ClipboardDeviceActionDone = serde_json::from_value(answered.body).unwrap();
        assert_eq!(acted.action_name, "pin");
        assert!(
            device::read(&*desk_store, &read).unwrap().clipboard_items[0].pinned,
            "pinned on the desktop at once"
        );

        // The relay pushes it; the server's search shows it pinned.
        let mut pinned_on_server = false;
        for _ in 0..100 {
            let found: ClipboardSearchResult = phone_ui
                .ask("clipboard.search", json!({ "query": "", "limit": 10 }))
                .await;
            if found
                .clipboard_items
                .first()
                .is_some_and(|found| found.pinned)
            {
                pinned_on_server = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(pinned_on_server, "the server's search shows the pin");
    }

    /// The whole chain for an image: a phone's copy and its bytes go to the real
    /// server; the desktop folds the copy, and a paste fetches the bytes and puts
    /// the image on the system clipboard.
    #[cfg(desktop)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_phone_image_copy_is_fetched_and_pasted_on_the_desktop() {
        use crate::discovery::joined::SmtpSink;
        use heem_protocol::MessageId;
        use heem_protocol::clipboard::ClipboardDeviceHistory;
        use heem_protocol::sync::Change;
        use heem_server::{ServerConfig, start};

        let data = tempfile::tempdir().unwrap();
        let mut config = ServerConfig::new(data.path());
        config.https_port = 0;
        config.http_port = 0;
        config.announce_on_mdns = false;
        let server = start(config).await.expect("the server starts");
        let sink = SmtpSink::start().await;
        let address = format!("127.0.0.1:{}", server.https_addr.port());
        let key = server.server_key_fingerprint.clone();

        let (_phone_ui, phone_store, phone, _phone_dir) =
            device(&address, &key, &sink, "Phone", true).await;
        let (_desk_ui, desk_store, _desk, _desk_dir) =
            device(&address, &key, &sink, "Desk", false).await;
        let person = phone
            .person
            .clone()
            .expect("a personal device has a person");

        // The phone copies an image: the event says what the bytes are.
        let png_bytes =
            crate::clipboard_contents::png_from_rgba(1, 2, &[1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        let item_id = ClipboardItemId("phone-image-1".to_owned());
        let mut copied = heem_core::clipboard::copied_event(
            item_id.clone(),
            Some("Image"),
            None,
            None,
            phone.device.clone(),
            Timestamp(10),
            false,
        );
        copied.content_kind = "image".to_owned();
        copied.content = Some(heem_protocol::clipboard::ClipboardContent {
            media_type: "image/png".to_owned(),
            file_name: None,
            size_bytes: png_bytes.len() as u64,
            content_sha256: crate::clipboard_contents::sha256_hex(&png_bytes),
        });
        SyncClient::new(phone_store.sync_stores())
            .change(Change {
                change: heem_protocol::ids::ChangeId("clipboard-chain-image".to_owned()),
                log: LogId::Person(person),
                record_key: Some(heem_core::clipboard::clipboard_record_key(&item_id)),
                based_on: None,
                creates_record: false,
                kind: CLIPBOARD_COPIED.to_owned(),
                data: serde_json::to_value(&copied).unwrap(),
            })
            .await
            .unwrap();

        // The bytes follow once the server has recorded the copy.
        let phone_connection = connection_of(&phone_store, &address, &key);
        let fetcher = crate::figures::SnapshotFetcher::new(&phone_connection().unwrap()).unwrap();
        let mut uploaded = false;
        for _ in 0..100 {
            if fetcher
                .put_clipboard_content(&item_id.0, "image/png", png_bytes.clone())
                .await
                .is_ok()
            {
                uploaded = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(uploaded, "the server took the bytes");

        // The desktop reads its history: the image is there, its bytes are not.
        let desk_connection = connection_of(&desk_store, &address, &key);
        let sync = SyncClient::new(desk_store.sync_stores());
        let system_clipboard = heem_core::clipboard::memory::MemorySystemClipboard::default();
        let read = ClipboardDeviceHistoryRead {
            query: None,
            limit: 10,
        };
        let mut history = ClipboardDeviceHistory {
            clipboard_items: vec![],
        };
        for _ in 0..100 {
            let answered = answer_with(
                &desk_store,
                &sync,
                &desk_connection,
                &system_clipboard,
                &NoOpener,
                None,
                &Envelope::new(MessageId(1), &read).unwrap(),
            )
            .await
            .unwrap()
            .unwrap()
            .unwrap();
            history = serde_json::from_value(answered.body).unwrap();
            if !history.clipboard_items.is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert_eq!(history.clipboard_items.len(), 1);
        assert_eq!(history.clipboard_items[0].content_kind, "image");
        assert!(!history.clipboard_items[0].content_on_device);

        // A paste fetches the bytes, checks them and puts the image on the clipboard.
        let paste = ClipboardDevicePaste {
            clipboard_item_id: item_id,
            plain_text_only: false,
        };
        answer_with(
            &desk_store,
            &sync,
            &desk_connection,
            &system_clipboard,
            &NoOpener,
            None,
            &Envelope::new(MessageId(2), &paste).unwrap(),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        assert_eq!(system_clipboard.written_image(), Some(png_bytes));
        let kept = device::read(&*desk_store, &read).unwrap();
        assert!(kept.clipboard_items[0].content_on_device);
    }

    #[test]
    fn folded_clipboard_events_are_found_pinned_and_deleted_ones_are_gone() {
        let directory = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(directory.path().join("device.db")).unwrap();
        let events = [
            event(
                1,
                CLIPBOARD_COPIED,
                copied("a", "the quarterly invoice number 4471", 10),
            ),
            event(2, CLIPBOARD_COPIED, copied("b", "hello there", 20)),
            event(
                3,
                CLIPBOARD_PINNED,
                json!({"clipboard_item_id": "a", "pinned": true}),
            ),
            event(4, CLIPBOARD_DELETED, json!({"clipboard_item_id": "b"})),
            event(5, CLIPBOARD_COPIED, copied("c", "second note", 30)),
        ];
        for event in &events {
            device::fold_event(&store, None, event).unwrap();
        }
        let found = device::read(
            &store,
            &ClipboardDeviceHistoryRead {
                query: Some("invoice".to_owned()),
                limit: 10,
            },
        )
        .unwrap();
        assert_eq!(found.clipboard_items.len(), 1);
        assert!(found.clipboard_items[0].pinned);
        let all = device::read(
            &store,
            &ClipboardDeviceHistoryRead {
                query: None,
                limit: 10,
            },
        )
        .unwrap();
        let ids: Vec<_> = all
            .clipboard_items
            .iter()
            .map(|item| item.clipboard_item_id.0.as_str())
            .collect();
        assert_eq!(ids, ["c", "a"]);
    }
}

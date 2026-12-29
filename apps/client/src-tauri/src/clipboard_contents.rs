//! The bytes of image and file copies: made from what the system clipboard held,
//! sent to the server in the background, fetched when another device's copy is
//! picked, and put back on the system clipboard.
//!
//! The history rows and the file on the device are the store's
//! (`crates/device-store/src/clipboard.rs`); the server's route is `PUT/GET /clipboard/contents/{id}`
//! with the device's bearer credential.

use std::path::{Path, PathBuf};

use heem_core::clipboard::device::SystemClipboard;
use heem_core::ports::PortError;
use heem_protocol::clipboard::ClipboardContent;
use sha2::{Digest, Sha256};

use crate::figures::{ConnectionSource, SnapshotFetcher};
use crate::storage::DeviceStore;
use crate::storage::clipboard::{StagedContentFile, StoredClipboardRow};

/// What a copy of an image or a file came to.
pub struct Captured {
    pub content_kind: &'static str,
    pub plain_text: String,
    pub content: ClipboardContent,
    pub source: CapturedSource,
    /// Over the limit: the bytes stay on this device, and the copy is never
    /// queued or uploaded.
    pub local_only: bool,
}

/// Where the bytes of a capture are read from.
pub enum CapturedSource {
    Bytes(Vec<u8>),
    /// A file, copied into local storage by streaming, so it is never held whole.
    Path(PathBuf),
}

impl Captured {
    /// Stage the bytes in a temp file of the device's content folder. The capture
    /// publishes it (renames it to the item id) under the store's lock, so a sign-out
    /// in between leaves no file. A file is streamed and hashed while it is copied, and
    /// the size, the hash and whether it is over the limit are taken from what was copied.
    pub fn stage(
        &mut self,
        store: &DeviceStore,
        item_id: &str,
        max_bytes: u64,
    ) -> Result<StagedContentFile, PortError> {
        match &self.source {
            CapturedSource::Bytes(bytes) => {
                store.write_clipboard_temp_file(item_id, &mut std::io::Cursor::new(bytes))
            }
            CapturedSource::Path(path) => {
                let file = std::fs::File::open(path)
                    .map_err(|error| PortError::other(format!("clipboard file: {error}")))?;
                let mut reader = HashingReader {
                    inner: file,
                    hasher: Sha256::new(),
                    size: 0,
                };
                let staged = store.write_clipboard_temp_file(item_id, &mut reader)?;
                self.content.size_bytes = reader.size;
                self.content.content_sha256 = reader
                    .hasher
                    .finalize()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                self.local_only = reader.size > max_bytes;
                Ok(staged)
            }
        }
    }
}

/// Counts and hashes what passes through while it is copied.
struct HashingReader<R> {
    inner: R,
    hasher: Sha256,
    size: u64,
}

impl<R: std::io::Read> std::io::Read for HashingReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.hasher.update(&buffer[..read]);
        self.size += read as u64;
        Ok(read)
    }
}

/// The SHA-256 of bytes, in lower-case hex.
pub fn sha256_hex(content_bytes: &[u8]) -> String {
    Sha256::digest(content_bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The media type of a file, from its extension.
fn media_type_of(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("pdf") => "application/pdf",
        Some("txt" | "md") => "text/plain",
        Some("html" | "htm") => "text/html",
        Some("json") => "application/json",
        Some("zip") => "application/zip",
        Some("mp3") => "audio/mpeg",
        Some("mp4") => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn png_error(error: impl std::fmt::Display) -> PortError {
    PortError::other(format!("clipboard image: {error}"))
}

/// The most pixels an image may have to be decoded for pasting: 64 megapixels, which
/// is 256 MiB as RGBA.
const MAX_DECODED_PIXELS: u64 = 64 * 1024 * 1024;

fn check_pixel_count(width: u32, height: u32) -> Result<(), PortError> {
    if u64::from(width) * u64::from(height) > MAX_DECODED_PIXELS {
        return Err(png_error("too many pixels"));
    }
    Ok(())
}

/// A PNG file of 8-bit RGBA pixels.
pub fn png_from_rgba(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>, PortError> {
    let mut png_bytes = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut png_bytes,
        u32::try_from(width).map_err(png_error)?,
        u32::try_from(height).map_err(png_error)?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(png_error)?;
    writer.write_image_data(rgba).map_err(png_error)?;
    writer.finish().map_err(png_error)?;
    Ok(png_bytes)
}

/// The width, height and 8-bit RGBA pixels of a PNG file.
pub fn rgba_from_png(png_bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), PortError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(png_error)?;
    check_pixel_count(reader.info().width, reader.info().height)?;
    let mut pixels = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or_else(|| png_error("too large"))?
    ];
    let frame = reader.next_frame(&mut pixels).map_err(png_error)?;
    pixels.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => pixels,
        png::ColorType::Rgb => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|[red, green, blue]| [*red, *green, *blue, 255])
            .collect(),
        png::ColorType::Grayscale => pixels
            .iter()
            .flat_map(|gray| [*gray, *gray, *gray, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|[gray, alpha]| [*gray, *gray, *gray, *alpha])
            .collect(),
        png::ColorType::Indexed => return Err(png_error("an indexed image was not expanded")),
    };
    let width = usize::try_from(frame.width).map_err(png_error)?;
    let height = usize::try_from(frame.height).map_err(png_error)?;
    Ok((width, height, rgba))
}

/// The width, height and 8-bit RGBA pixels of a PNG or JPEG file, which are the two
/// formats the desktop can paste.
pub fn rgba_from_image(image_bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), PortError> {
    if image_bytes.starts_with(b"\x89PNG") {
        return rgba_from_png(image_bytes);
    }
    // The size is read from the header first, so a huge image is refused before any
    // pixel memory is allocated.
    let (header_width, header_height) = image::ImageReader::with_format(
        std::io::Cursor::new(image_bytes),
        image::ImageFormat::Jpeg,
    )
    .into_dimensions()
    .map_err(png_error)?;
    check_pixel_count(header_width, header_height)?;
    let decoded = image::load_from_memory_with_format(image_bytes, image::ImageFormat::Jpeg)
        .map_err(png_error)?
        .into_rgba8();
    let width = usize::try_from(decoded.width()).map_err(png_error)?;
    let height = usize::try_from(decoded.height()).map_err(png_error)?;
    Ok((width, height, decoded.into_raw()))
}

/// An image the system clipboard held, as a PNG.
pub fn captured_image(
    width: usize,
    height: usize,
    rgba: &[u8],
    max_bytes: u64,
) -> Result<Captured, PortError> {
    let content_bytes = png_from_rgba(width, height, rgba)?;
    Ok(Captured {
        content_kind: "image",
        plain_text: "Image".to_owned(),
        content: ClipboardContent {
            media_type: "image/png".to_owned(),
            file_name: None,
            size_bytes: content_bytes.len() as u64,
            content_sha256: sha256_hex(&content_bytes),
        },
        local_only: content_bytes.len() as u64 > max_bytes,
        source: CapturedSource::Bytes(content_bytes),
    })
}

/// A file the system clipboard named. `None` when it is not a regular file.
pub fn captured_file(path: &Path, max_bytes: u64) -> Result<Option<Captured>, PortError> {
    let Ok(metadata) = std::fs::metadata(path) else {
        return Ok(None);
    };
    if !metadata.is_file() {
        return Ok(None);
    }
    let file_name = path.file_name().map_or_else(
        || "File".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    // The size and hash are filled in by `Captured::keep`, from what is copied.
    Ok(Some(Captured {
        content_kind: "file",
        plain_text: file_name.clone(),
        content: ClipboardContent {
            media_type: media_type_of(path).to_owned(),
            file_name: Some(file_name),
            size_bytes: metadata.len(),
            content_sha256: String::new(),
        },
        local_only: metadata.len() > max_bytes,
        source: CapturedSource::Path(path.to_owned()),
    }))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

/// Send the bytes of the copies made on this device that the server does not
/// hold yet. Stops at the first failure; the next call tries again. Returns
/// how many were sent.
pub async fn upload_pending(
    store: &DeviceStore,
    connection: &ConnectionSource,
) -> Result<usize, PortError> {
    let Some(own) = store.signed_in_generation()? else {
        return Ok(0);
    };
    let pending = store.pending_clipboard_uploads(&own.device.0)?;
    if pending.is_empty() {
        return Ok(0);
    }
    let Some(target) = connection() else {
        return Ok(0);
    };
    let fetcher = SnapshotFetcher::new(&target)?;
    let mut sent = 0;
    for row in pending {
        let Some(content) = &row.item.content else {
            continue;
        };
        let Some(path) = content
            .local_file_name
            .as_deref()
            .and_then(|name| store.clipboard_content_path(name))
        else {
            continue;
        };
        let content_bytes = std::fs::read(path)
            .map_err(|error| PortError::other(format!("clipboard content: {error}")))?;
        fetcher
            .put_clipboard_content(
                &row.item.clipboard_item_id,
                &content.media_type,
                content_bytes,
            )
            .await?;
        store.mark_clipboard_content_uploaded(&row.item.clipboard_item_id, now_ms())?;
        sent += 1;
    }
    Ok(sent)
}

/// The kept file of an item's bytes: on this device, or fetched from the server
/// and kept. The bytes must match the item's SHA-256.
async fn local_content_path(
    store: &DeviceStore,
    connection: &ConnectionSource,
    row: &StoredClipboardRow,
) -> Result<PathBuf, PortError> {
    let id = &row.item.clipboard_item_id;
    let content = row
        .item
        .content
        .as_ref()
        .ok_or_else(|| PortError::other("clipboard item has no content"))?;
    if let Some(path) = content
        .local_file_name
        .as_deref()
        .and_then(|name| store.clipboard_content_path(name))
    {
        return Ok(path);
    }
    let target = connection().ok_or_else(|| PortError::unavailable("not connected"))?;
    // Read before the fetch: a sign-out during it must not get the bytes kept.
    let generation = store.reset_generation();
    let content_bytes = SnapshotFetcher::new(&target)?
        .get_clipboard_content(id)
        .await?
        .ok_or_else(|| PortError::unavailable("the content is not on the server yet"))?;
    if sha256_hex(&content_bytes) != content.content_sha256 {
        return Err(PortError::other(
            "clipboard content does not match its hash",
        ));
    }
    let kept = store.keep_clipboard_content_bytes(id, &content_bytes, generation);
    if !kept.await? {
        return Err(PortError::other("clipboard item is gone"));
    }
    store
        .clipboard_content_path(id)
        .ok_or_else(|| PortError::other("clipboard content was not kept"))
}

/// Put an image or file item on the system clipboard: an image as an image, a
/// file as a one-file list under its own name. The bytes are fetched first when
/// they are not on this device.
pub async fn paste<C: SystemClipboard + Sync + ?Sized>(
    store: &DeviceStore,
    connection: &ConnectionSource,
    system_clipboard: &C,
    row: &StoredClipboardRow,
) -> Result<(), PortError> {
    let generation = store.reset_generation();
    let path = local_content_path(store, connection, row).await?;
    if row.item.content_kind == "image" {
        let content_bytes = std::fs::read(&path)
            .map_err(|error| PortError::other(format!("clipboard content: {error}")))?;
        // Home may have removed the device while it was fetched.
        store.may_still_hand_out(generation)?;
        return system_clipboard.write_image(&content_bytes);
    }
    let file_name = row
        .item
        .content
        .as_ref()
        .and_then(|content| content.file_name.as_deref())
        .and_then(|name| Path::new(name).file_name())
        .map_or_else(|| "file".into(), std::ffi::OsStr::to_os_string);
    let pasted = path
        .parent()
        .ok_or_else(|| PortError::other("clipboard content has no folder"))?
        .join("pasted-files")
        .join(&row.item.clipboard_item_id)
        .join(file_name);
    if let Some(folder) = pasted.parent() {
        crate::storage::clipboard::create_private_dir_all(folder)
            .map_err(|error| PortError::other(format!("clipboard file: {error}")))?;
    }
    std::fs::File::open(&path)
        .and_then(|mut source| crate::storage::clipboard::write_private_file(&pasted, &mut source))
        .map_err(|error| PortError::other(format!("clipboard file: {error}")))?;
    store.may_still_hand_out(generation)?;
    system_clipboard.write_files(&[pasted])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jpeg_image_is_decoded_for_pasting() {
        let mut jpeg_bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg_bytes)
            .encode(&[200; 8 * 4 * 3], 8, 4, image::ExtendedColorType::Rgb8)
            .unwrap();
        let (width, height, rgba) = rgba_from_image(&jpeg_bytes).unwrap();
        assert_eq!((width, height, rgba.len()), (8, 4, 8 * 4 * 4));
        let png_bytes = png_from_rgba(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        assert_eq!(rgba_from_image(&png_bytes).unwrap().0, 2);
    }

    #[test]
    fn an_image_with_too_many_pixels_is_refused_before_decoding() {
        let mut jpeg_bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg_bytes)
            .encode(&[0; 3], 1, 1, image::ExtendedColorType::Rgb8)
            .unwrap();
        // Patch the header's height and width (SOF0: height, then width) to 13,000.
        let sof = jpeg_bytes
            .windows(2)
            .position(|pair| pair == [0xFF, 0xC0])
            .unwrap();
        jpeg_bytes[sof + 5..sof + 9].copy_from_slice(&[0x32, 0xC8, 0x32, 0xC8]);
        assert!(rgba_from_image(&jpeg_bytes).is_err());
    }
}

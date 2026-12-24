//! The own icon of an application: the entry's `Icon` key, an absolute path or
//! a name in the icon theme, found by the freedesktop icon theme rules (the
//! person's theme, its parents, `hicolor`, then `pixmaps`), and handed to the
//! page as a data address for an image element. PNG and SVG only; anything
//! else, anything too big and any failure is "no icon", and the page shows the
//! default one.

use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// The biggest icon file read. A larger one is not shown.
const MAX_ICON_BYTES: u64 = 256 * 1024;

/// The size the icon is looked up at, in logical pixels (the row shows 20).
const LOOKUP_SIZE: u16 = 48;

/// The data address of the icon this `Icon` key names, if there is one to show.
/// `theme` is the directory ID of the person's icon theme, from [`current_theme`].
pub fn icon_data_url(icon: &str, theme: &str) -> Option<String> {
    let path = if icon.starts_with('/') {
        PathBuf::from(icon)
    } else if icon.is_empty() || icon.contains('/') {
        return None;
    } else {
        theme_icon_path(icon, theme)?
    };
    data_url_of_file(&path)
}

/// The directory ID of the person's icon theme (what `gsettings` holds, such
/// as `Yaru-blue`, not the theme's display name), `hicolor` when it is not
/// known. It starts a process, so it is read once for a batch of icons.
pub fn current_theme() -> String {
    #[cfg(target_os = "linux")]
    {
        let output = crate::child_environment::command("gsettings")
            .args(["get", "org.gnome.desktop.interface", "icon-theme"])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output();
        if let Ok(output) = output
            && output.status.success()
            && let Ok(text) = String::from_utf8(output.stdout)
        {
            let id = text.trim().trim_matches('\'');
            if !id.is_empty() && !id.contains('/') {
                return id.to_owned();
            }
        }
    }
    "hicolor".to_owned()
}

#[cfg(target_os = "linux")]
fn theme_icon_path(name: &str, theme: &str) -> Option<PathBuf> {
    freedesktop_icons::lookup(name)
        .with_theme(theme)
        .with_size(LOOKUP_SIZE)
        .with_cache()
        .find()
}

#[cfg(not(target_os = "linux"))]
fn theme_icon_path(_name: &str, _theme: &str) -> Option<PathBuf> {
    None
}

/// The data address of a PNG or SVG file, when it is a regular file of
/// reasonable size whose first bytes agree with its extension.
pub fn data_url_of_file(path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let media_type = match extension.as_str() {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => return None,
    };
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_ICON_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_ICON_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_ICON_BYTES || !looks_like(media_type, &bytes) {
        return None;
    }
    Some(format!(
        "data:{media_type};base64,{}",
        STANDARD.encode(bytes)
    ))
}

fn looks_like(media_type: &str, bytes: &[u8]) -> bool {
    if media_type == "image/png" {
        return bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    }
    // SVG is text: an `<svg` tag near the start, after an XML header or comments.
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]);
    head.contains("<svg")
}

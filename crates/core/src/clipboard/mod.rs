//! Clipboard: cleaning copied HTML and building the `clipboard.copied` payload.
//!
//! Copied HTML is cleaned before it is stored or synced: no scripts, no event
//! handlers and no remote resource. A remote image loses its address and keeps its
//! `alt` text, marked with `data-remote-image="true"`.

use std::borrow::Cow;
use std::collections::HashSet;

use ammonia::Builder;
use heem_protocol::clipboard::{ClipboardCopied, ClipboardItemId};
use heem_protocol::ids::{DeviceId, Timestamp};

pub mod device;
pub mod memory;
pub mod search;

#[cfg(test)]
mod tests;

/// Marks an image whose remote address was removed.
const REMOTE_IMAGE_MARKER: &str = "data-remote-image=\"true\"";

/// Cleans copied HTML: scripts, styles, forms, frames, event handlers, `link`
/// and `srcset` are removed, and so is every image address that is not a `data:`
/// URL. Links keep their `href` with `rel="noopener noreferrer"`.
pub fn clean_html(html: &str) -> String {
    let cleaned = html_cleaner().clean(html).to_string();
    mark_remote_images(&cleaned)
}

fn html_cleaner() -> Builder<'static> {
    let mut builder = Builder::default();
    builder
        .add_url_schemes(["data"])
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            ("img", "src") => value.starts_with("data:").then_some(Cow::Borrowed(value)),
            (_, "href") if value.starts_with("data:") => None,
            _ => Some(Cow::Borrowed(value)),
        });
    builder
}

/// Adds the marker to every `img` tag that lost its `src`.
fn mark_remote_images(cleaned: &str) -> String {
    let mut out = String::with_capacity(cleaned.len());
    let mut rest = cleaned;
    while let Some(start) = rest.find("<img") {
        let (before, from_tag) = rest.split_at(start);
        out.push_str(before);
        let end = from_tag.find('>').map_or(from_tag.len(), |at| at + 1);
        let (tag, after) = from_tag.split_at(end);
        out.push_str("<img");
        let attributes = &tag["<img".len()..];
        if !attributes.contains(" src=") {
            out.push(' ');
            out.push_str(REMOTE_IMAGE_MARKER);
        }
        out.push_str(attributes);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The text of HTML without its tags. Scripts and styles are dropped.
pub fn html_to_plain_text(html: &str) -> String {
    let stripped = Builder::empty()
        .tags(HashSet::new())
        .clean(html)
        .to_string();
    stripped
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// The record key of every event about one clipboard item, on a device and on
/// the server alike.
pub fn clipboard_record_key(item: &ClipboardItemId) -> String {
    format!("clipboard:{}", item.0)
}

/// Whether a record key belongs to the clipboard.
pub fn is_clipboard_record_key(key: &str) -> bool {
    key.starts_with("clipboard:")
}

/// Builds the payload of `clipboard.copied`. With HTML the item is `html`: its
/// HTML is cleaned and, when no text came with it, the text is taken from it.
/// Without HTML the item is `text`.
pub fn copied_event(
    clipboard_item_id: ClipboardItemId,
    plain_text: Option<&str>,
    html: Option<&str>,
    source_app_name: Option<String>,
    source_device_id: DeviceId,
    copied_at: Timestamp,
    from_password_manager: bool,
) -> ClipboardCopied {
    let cleaned_html = html.map(clean_html);
    let plain_text = match (plain_text, html) {
        (Some(text), _) if !text.is_empty() => text.to_owned(),
        (_, Some(html)) => html_to_plain_text(html),
        _ => String::new(),
    };
    ClipboardCopied {
        clipboard_item_id,
        content_kind: if cleaned_html.is_some() {
            "html"
        } else {
            "text"
        }
        .to_owned(),
        plain_text,
        content: None,
        cleaned_html,
        source_app_name,
        source_device_id,
        copied_at,
        from_password_manager,
    }
}

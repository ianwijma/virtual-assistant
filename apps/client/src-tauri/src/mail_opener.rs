//! "Open in mail" on an email card: the system's default mail opener shows the
//! message, found by its Message-ID (see docs/design/technical/server/email.md).
//! The Message-ID comes from outside: it is encoded before it goes into an
//! address, and a program gets it as an argument, never through a shell.

/// The one line for every way it can fail.
const NOTHING_OPENED: &str = "No mail application could be opened.";

/// The most bytes of a Message-ID that is looked for: the length of a mail line.
const MAX_MESSAGE_ID: usize = 998;

/// Gmail's inbox in the browser.
#[cfg(target_os = "linux")]
const GMAIL: &str = "https://mail.google.com/mail/u/0/";

/// A Message-ID as it may go into an address: without its angle brackets, and
/// with everything percent-encoded that is not a plain character or in `keep`.
/// `None` when there is none, or it cannot be one.
fn encoded_message_id(header: Option<&str>, keep: &str) -> Option<String> {
    let header = header?.trim();
    let header = header.strip_prefix('<').unwrap_or(header);
    let id = header.strip_suffix('>').unwrap_or(header);
    if id.is_empty() || id.len() > MAX_MESSAGE_ID || id.chars().any(char::is_control) {
        return None;
    }
    let mut encoded = String::with_capacity(id.len());
    for byte in id.bytes() {
        let plain = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~')
            || keep.as_bytes().contains(&byte);
        if plain {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    Some(encoded)
}

/// The `mid:` link of a message (RFC 2392).
fn mid_link(header: Option<&str>) -> Option<String> {
    encoded_message_id(header, "@").map(|id| format!("mid:{id}"))
}

/// Gmail's search for a message, or its inbox when there is no Message-ID.
#[cfg(target_os = "linux")]
fn gmail_address(header: Option<&str>) -> String {
    match encoded_message_id(header, "") {
        Some(id) => format!("{GMAIL}#search/rfc822msgid%3A{id}"),
        None => GMAIL.to_owned(),
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::{gmail_address, mid_link};
    use crate::applications::desktop_entry::{DesktopEntry, Environment, read_entry};
    use crate::applications::launch::{command_of, start};
    use crate::applications::xdg_data_dirs;

    /// How long the whole attempt may take.
    const WAIT: Duration = Duration::from_secs(5);

    /// What the mail opener is started with: a browser gets Gmail's address, an
    /// application that opens `mid:` links gets the message's, and any other
    /// gets nothing, so it opens at its inbox.
    pub(super) fn link_for(entry: &DesktopEntry, header: Option<&str>) -> Option<String> {
        let opens = |scheme: &str| entry.mime_types.iter().any(|known| known == scheme);
        if opens("x-scheme-handler/https") {
            Some(gmail_address(header))
        } else if opens("x-scheme-handler/mid") {
            mid_link(header)
        } else {
            None
        }
    }

    /// The desktop file id of the default mail opener.
    fn mail_handler(deadline: Instant) -> Option<String> {
        let mut child = crate::child_environment::command("xdg-mime")
            .args(["query", "default", "x-scheme-handler/mailto"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        while child.try_wait().ok()?.is_none() {
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let output = child.wait_with_output().ok()?;
        let id = String::from_utf8(output.stdout).ok()?.trim().to_owned();
        (!id.is_empty() && !id.contains('/')).then_some(id)
    }

    fn open_by_handler(header: Option<String>) -> Option<()> {
        let id = mail_handler(Instant::now() + WAIT)?;
        let (path, entry) = xdg_data_dirs().into_iter().find_map(|dir| {
            let path = dir.join("applications").join(&id);
            read_entry(&path).map(|entry| (path, entry))
        })?;
        if entry.terminal || entry.hidden {
            return None;
        }
        let link = link_for(&entry, header.as_deref());
        let (arguments, folder) = command_of(
            &entry,
            &path.to_string_lossy(),
            &Environment::from_process(),
            link.as_deref(),
        )
        .ok()?;
        start(&arguments, folder, &id).ok()
    }

    pub(super) fn open(header: Option<String>) -> bool {
        let (done, result) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(open_by_handler(header).is_some());
        });
        result.recv_timeout(WAIT).unwrap_or(false)
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    pub(super) fn open(header: Option<String>) -> bool {
        super::mid_link(header.as_deref())
            .is_some_and(|link| tauri_plugin_opener::open_url(link, None::<&str>).is_ok())
    }
}

/// Open a message in the person's mail application. Only a window with a
/// conversation shows emails, so only such a one may ask.
#[tauri::command]
pub async fn open_email_in_mail(
    window: tauri::WebviewWindow,
    message_id_header: Option<String>,
) -> Result<(), String> {
    if !crate::open_page::shows_cards(window.label()) {
        return Err(NOTHING_OPENED.to_owned());
    }
    let opened = tauri::async_runtime::spawn_blocking(move || system::open(message_id_header))
        .await
        .unwrap_or(false);
    if opened {
        Ok(())
    } else {
        Err(NOTHING_OPENED.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn a_message_id_is_encoded_into_an_address() {
        let header = Some(r#"<a&b" c%@example.com>"#);
        assert_eq!(
            mid_link(header).as_deref(),
            Some("mid:a%26b%22%20c%25@example.com")
        );
        assert_eq!(
            gmail_address(header),
            "https://mail.google.com/mail/u/0/#search/rfc822msgid%3Aa%26b%22%20c%25%40example.com"
        );
        assert_eq!(mid_link(Some("<a\nb>")), None);
        assert_eq!(mid_link(Some("<>")), None);
        assert_eq!(gmail_address(None), GMAIL);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn each_kind_of_mail_opener_gets_its_own_argument() {
        use crate::applications::desktop_entry::parse_desktop_entry;

        let entry = |types: &str| {
            parse_desktop_entry(&format!(
                "[Desktop Entry]\nType=Application\nExec=x %u\nMimeType={types}\n"
            ))
        };
        let link = |types: &str| system::link_for(&entry(types), Some("1@example.com"));
        let browser = "text/html;x-scheme-handler/https;x-scheme-handler/mailto;";
        assert!(link(browser).unwrap().starts_with(GMAIL));
        assert_eq!(
            link("x-scheme-handler/mailto;x-scheme-handler/mid;").as_deref(),
            Some("mid:1@example.com")
        );
        assert_eq!(link("x-scheme-handler/mailto;"), None);
    }
}

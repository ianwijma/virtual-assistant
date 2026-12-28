//! What the app's own windows tell each other. A page sends a message with one
//! command, and this side says which window it came from and who hears it. So
//! the assistant's window needs no right to send events: it shows words and
//! cards from outside, and other windows trust events such as the state of the
//! microphone.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, WebviewWindow};

use crate::assistant_window::ASSISTANT_WINDOW;
use crate::launcher::LAUNCHER_WINDOW;

/// The event that carries a message to the pages.
const MESSAGE_EVENT: &str = "window-message";

const MAIN_WINDOW: &str = "main";

/// The messages there are.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum WindowMessage {
    /// About the conversation that the windows show. Its words are those of
    /// `packages/screens/src/chat/conversationPeer.ts`.
    Conversation { peer_message: serde_json::Value },
    /// This player starts to play in the window that says so.
    PlayerStarts { player_id: String },
    /// The person picked this assistant.
    AssistantPicked { assistant_id: String },
    /// The window shows this assistant.
    AssistantShown { assistant_id: String },
}

/// A message with where it comes from. Every page hears the event, so it names
/// the windows it is for.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SentMessage {
    from_window: String,
    to_windows: &'static [&'static str],
    message: WindowMessage,
}

/// Who hears this message of the window `from`. Nobody, when that window has no
/// say in it.
fn receivers(from: &str, message: &WindowMessage) -> &'static [&'static str] {
    use WindowMessage::{AssistantPicked, AssistantShown, Conversation, PlayerStarts};
    match (message, from) {
        // The assistant's window owns the conversation, the others are its mirrors.
        (Conversation { .. }, MAIN_WINDOW | LAUNCHER_WINDOW) => &[ASSISTANT_WINDOW],
        (Conversation { .. }, ASSISTANT_WINDOW) => &[MAIN_WINDOW, LAUNCHER_WINDOW],
        // One window sounds at a time, and all show the assistant that was picked.
        (PlayerStarts { .. } | AssistantPicked { .. }, MAIN_WINDOW) => {
            &[ASSISTANT_WINDOW, LAUNCHER_WINDOW]
        }
        (PlayerStarts { .. } | AssistantPicked { .. }, ASSISTANT_WINDOW) => {
            &[MAIN_WINDOW, LAUNCHER_WINDOW]
        }
        (PlayerStarts { .. } | AssistantPicked { .. }, LAUNCHER_WINDOW) => {
            &[MAIN_WINDOW, ASSISTANT_WINDOW]
        }
        (AssistantShown { .. }, MAIN_WINDOW | ASSISTANT_WINDOW) => &[LAUNCHER_WINDOW],
        _ => &[],
    }
}

/// A page tells the other windows something.
#[tauri::command]
pub fn window_message_send(
    app: AppHandle,
    window: WebviewWindow,
    message: WindowMessage,
) -> Result<(), String> {
    let to_windows = receivers(window.label(), &message);
    if to_windows.is_empty() {
        return Ok(());
    }
    let sent = SentMessage {
        from_window: window.label().to_owned(),
        to_windows,
        message,
    };
    app.emit(MESSAGE_EVENT, sent)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_reaches_only_the_windows_a_message_is_for() {
        let read = |text: &str| serde_json::from_str::<WindowMessage>(text);
        let conversation =
            read(r#"{"kind":"conversation","peerMessage":{"kind":"released"}}"#).unwrap();
        assert_eq!(receivers("assistant", &conversation), ["main", "launcher"]);
        assert_eq!(receivers("main", &conversation), ["assistant"]);
        assert_eq!(receivers("launcher", &conversation), ["assistant"]);
        assert!(receivers("cards", &conversation).is_empty());
        let shown = read(r#"{"kind":"assistant_shown","assistantId":"a1"}"#).unwrap();
        assert_eq!(receivers("assistant", &shown), ["launcher"]);
        // Another event cannot be sent this way.
        assert!(read(r#"{"kind":"heem-listening:status","muted":true}"#).is_err());
    }
}

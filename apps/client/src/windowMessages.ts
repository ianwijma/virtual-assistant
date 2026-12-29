// What the app's own windows tell each other. The desktop passes it on
// (apps/client/src-tauri/src/window_messages.rs): it knows which window sends,
// and which windows a message is for.
import type { PeerMessage } from "@heem/screens";
import { onDesktopEvent } from "./tauriPlatform/desktopEvent";

/** The messages there are. Mirrors `WindowMessage` of the desktop. */
type WindowMessage =
  /** About the conversation that both windows show. */
  | { kind: "conversation"; peerMessage: PeerMessage }
  /** This player starts to play in the window that says so. */
  | { kind: "player_starts"; playerId: string }
  /** The person picked this assistant. */
  | { kind: "assistant_picked"; assistantId: string }
  /** The window shows this assistant. */
  | { kind: "assistant_shown"; assistantId: string };

type SentMessage = { toWindows: string[]; message: WindowMessage };

const ownWindow = () =>
  new URLSearchParams(location.search).get("window") ?? "main";

// One after the other, so that they arrive in their order.
let sent: Promise<unknown> = Promise.resolve();

/** Tell the other windows. In a browser there are none. */
export function tellWindows(message: WindowMessage) {
  if (!("__TAURI_INTERNALS__" in window)) return;
  sent = sent
    .then(() => import("@tauri-apps/api/core"))
    .then(({ invoke }) => invoke("window_message_send", { message }))
    .catch((error) => console.warn("could not tell the other window", error));
}

/** Hear one kind of message that is for this window. */
export function onWindowMessage<Kind extends WindowMessage["kind"]>(
  kind: Kind,
  listener: (message: Extract<WindowMessage, { kind: Kind }>) => void,
): () => void {
  if (!("__TAURI_INTERNALS__" in window)) return () => {};
  return onDesktopEvent<SentMessage>(
    "window-message",
    ({ toWindows, message }) => {
      if (message.kind === kind && toWindows.includes(ownWindow()))
        listener(message as Extract<WindowMessage, { kind: Kind }>);
    },
  );
}

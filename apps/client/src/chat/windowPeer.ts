import type { ConversationPeer, PeerMessage } from "@heem/screens";
import { mainWindowIsOpen } from "../assistantWindow/assistantWindow";
import { onDesktopEvent } from "../settings/desktopEvent";

/** What the two windows with the conversation tell each other. */
const PEER_EVENT = "conversation-peer";
type FromWindow = { fromRole: ConversationPeer["role"]; message: PeerMessage };

/**
 * The other window with the conversation: the assistant's own window owns it,
 * and Chat in the main window is its mirror.
 */
export function windowPeer(role: ConversationPeer["role"]): ConversationPeer {
  // One after the other, so that they arrive in their order.
  let sent: Promise<unknown> = Promise.resolve();
  return {
    role,
    send(message) {
      sent = sent
        .then(() => import("@tauri-apps/api/event"))
        .then(({ emit }) => emit(PEER_EVENT, { fromRole: role, message }))
        .catch((error) =>
          console.warn("could not tell the other window", error),
        );
    },
    on: (listener) =>
      onDesktopEvent<FromWindow>(PEER_EVENT, ({ fromRole, message }) => {
        if (fromRole !== role) listener(message);
      }),
    // The assistant's window is there as long as the app runs.
    isThere: () =>
      role === "owner" ? mainWindowIsOpen() : Promise.resolve(true),
  };
}

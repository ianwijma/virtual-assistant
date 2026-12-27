import type { ConversationPeer } from "@heem/screens";
import { mainWindowIsOpen } from "../assistantWindow/assistantWindow";
import { onWindowMessage, tellWindows } from "../windowMessages";

/**
 * The other window with the conversation: the assistant's own window owns it,
 * and Chat in the main window is its mirror.
 */
export function windowPeer(role: ConversationPeer["role"]): ConversationPeer {
  return {
    role,
    send: (peerMessage) => tellWindows({ kind: "conversation", peerMessage }),
    on: (listener) =>
      onWindowMessage("conversation", ({ peerMessage }) =>
        listener(peerMessage),
      ),
    // The assistant's window is there as long as the app runs.
    isThere: () =>
      role === "owner" ? mainWindowIsOpen() : Promise.resolve(true),
  };
}

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { type Bridge, createBridge, type Transport } from "./bridge";

/** The app command that takes one string argument named `message`. */
export const TAURI_SEND_COMMAND = "bridge_send";
/** The event the app emits with every message from the core as a string. */
export const TAURI_MESSAGE_EVENT = "heem-bridge:message";

export function createTauriBridge(): Bridge {
  let unlisten: (() => void) | undefined;
  let closed = false;
  let ready: Promise<void> = Promise.resolve();

  const transport: Transport = {
    start(receive) {
      ready = listen<string>(TAURI_MESSAGE_EVENT, (event) =>
        receive(event.payload),
      ).then(
        (stop) => {
          // Closed before listen resolved: stop at once.
          if (closed) stop();
          else unlisten = stop;
        },
        (error) => {
          console.error("bridge: listen failed", error);
        },
      );
    },
    async post(text) {
      // Wait for the listener, so no answer is missed.
      await ready;
      await invoke(TAURI_SEND_COMMAND, { message: text });
    },
    close() {
      closed = true;
      unlisten?.();
      unlisten = undefined;
    },
  };

  return createBridge(transport);
}

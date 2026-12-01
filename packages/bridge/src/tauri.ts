import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { type Bridge, createBridge, type Transport } from "./bridge";

/** The app command that takes one string argument named `message`. */
export const TAURI_SEND_COMMAND = "bridge_send";
/** The app command the page calls once it listens; the app then emits messages. */
export const TAURI_READY_COMMAND = "bridge_ready";
/** The app command the page calls when it closes; the app then holds messages again. */
export const TAURI_CLOSED_COMMAND = "bridge_closed";
/** The event the app emits with every message from the core as a string. */
export const TAURI_MESSAGE_EVENT = "heem-bridge:message";

export function createTauriBridge(): Bridge {
  let unlisten: (() => void) | undefined;
  let closed = false;
  // Set once `bridge_ready` is invoked, so `close` knows the app forwards.
  let readyInvoked = false;
  let ready: Promise<void> = Promise.resolve();

  const transport: Transport = {
    start(receive, fail) {
      // Listen first, then tell the app: it holds its messages until then.
      ready = listen<string>(TAURI_MESSAGE_EVENT, (event) =>
        receive(event.payload),
      )
        .then((stop) => {
          // Closed before listen resolved: stop at once.
          if (closed) {
            stop();
            return;
          }
          unlisten = stop;
          readyInvoked = true;
          return invoke<void>(TAURI_READY_COMMAND);
        })
        .catch((error) => {
          fail(error);
          throw error;
        });
      // `post` sees the failure; nothing else waits on this promise.
      ready.catch(() => {});
    },
    async post(text) {
      // Wait for the listener, so no answer is missed.
      await ready;
      if (closed) return;
      await invoke(TAURI_SEND_COMMAND, { message: text });
    },
    close() {
      closed = true;
      unlisten?.();
      unlisten = undefined;
      // Tell the app to hold messages again. A failure is only logged.
      if (readyInvoked) {
        readyInvoked = false;
        invoke(TAURI_CLOSED_COMMAND).catch((error) =>
          console.error("bridge: closing the app side failed", error),
        );
      }
    },
  };

  return createBridge(transport);
}

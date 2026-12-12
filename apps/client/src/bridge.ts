import { type Bridge, createBridge, type Transport } from "@heem/bridge";
import { createTauriBridge } from "@heem/bridge/tauri";

/**
 * A transport that loads the fake core when it starts. The import sits behind
 * `import.meta.env.DEV`, so a release build holds neither the fake core nor
 * the reference conversation (`scripts/check-release-fakes.sh` proves it).
 */
function lazyFakeCoreTransport(): Transport {
  let inner: Transport | undefined;
  let closed = false;
  const waiting: string[] = [];
  return {
    post(text) {
      if (inner) return inner.post(text);
      waiting.push(text);
    },
    start(receive, fail, rejected) {
      Promise.all([import("./fakeCore"), import("@heem/bridge")]).then(
        ([{ createFakeCoreTransport }, { referenceConversation }]) => {
          if (closed) return;
          const transport = createFakeCoreTransport(referenceConversation);
          inner = transport;
          transport.start(receive, fail, rejected);
          for (const text of waiting.splice(0)) void transport.post(text);
        },
        fail,
      );
    },
    close() {
      closed = true;
      inner?.close();
    },
  };
}

/**
 * The Tauri bridge inside the app. A development build in a browser gets a
 * fake core; a release build in a browser has no core and says so.
 */
export function openBridge(): Bridge {
  if ("__TAURI_INTERNALS__" in window) return createTauriBridge();
  if (import.meta.env.DEV) return createBridge(lazyFakeCoreTransport());
  throw new Error("Heem has no core here: open the app, not the page.");
}

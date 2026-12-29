// Runs inside the Web Worker of the web app, whose core keeps the saved copy in
// this browser. The page's first message is `{ init: SavedCopyStart }`.
import init, { WasmBridge } from "#heem-bridge-wasm-app";
import type { SavedCopyStart } from "./saved-copy-worker";
import { postToPage, runCore } from "./worker-core";

runCore(init, async (first) => {
  const { databaseName, capabilities } = first as SavedCopyStart;
  try {
    return await WasmBridge.openSavedCopy(
      postToPage,
      databaseName,
      JSON.stringify(capabilities),
    );
  } catch (error) {
    const { reason, message } = error as { reason?: string; message?: string };
    postToPage({
      openFailed: {
        reason: reason ?? "other",
        message: message ?? String(error),
      },
    });
    throw error;
  }
});

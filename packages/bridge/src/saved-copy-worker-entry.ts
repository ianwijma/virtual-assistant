// Runs inside the Web Worker of the web app, whose core keeps the saved copy in
// this browser. The page's first message is `{ init: SavedCopyStart }`, or
// `{ init: SavedCopyClear }` for a worker that only clears the copy.
import init, { WasmBridge } from "#heem-bridge-wasm-app";
import { soundRequests } from "./core-sound";
import type { SavedCopyClear, SavedCopyStart } from "./saved-copy-worker";
import { postToPage, runCore, type WorkerFailure } from "./worker-core";

function failureOf(error: unknown): WorkerFailure {
  const { reason, message } = error as Partial<WorkerFailure>;
  return { reason: reason ?? "other", message: message ?? String(error) };
}

runCore(init, async (first) => {
  const asked = first as SavedCopyStart | SavedCopyClear;
  if ("clear" in asked) {
    try {
      await WasmBridge.clearSavedCopy(asked.clear);
      postToPage({ cleared: true });
    } catch (error) {
      postToPage({ clearFailed: failureOf(error) });
    }
    return undefined;
  }
  try {
    const core = await WasmBridge.openSavedCopy(
      postToPage,
      postToPage,
      asked.databaseName,
      JSON.stringify(asked.capabilities),
    );
    return {
      send: (text) => core.send(text),
      onRequest: soundRequests(core),
    };
  } catch (error) {
    postToPage({ openFailed: failureOf(error) });
    throw error;
  }
});

// Runs inside the Web Worker. Loads the core as WebAssembly and passes text through.
import init, { WasmBridge } from "#heem-bridge-wasm";

// Only the worker globals used here.
const scope = self as unknown as {
  postMessage(message: string | { failed: string; error: string }): void;
  addEventListener(
    type: "message",
    listener: (event: MessageEvent) => void,
  ): void;
};

let core: WasmBridge | undefined;
// Text that arrives before init has finished waits here, in order.
let queue: string[] | undefined = [];

function forward(text: string) {
  core?.send(text).catch((error) => {
    console.error("bridge worker: send failed", error);
    // Tell the page which message failed, so it can reject the request.
    scope.postMessage({ failed: text, error: String(error) });
  });
}

// Set when init failed: nothing is queued or forwarded any more.
let failed = false;

scope.addEventListener("message", (event) => {
  if (typeof event.data !== "string" || failed) return;
  if (queue) queue.push(event.data);
  else forward(event.data);
});

init()
  .then(() => {
    core = new WasmBridge((text) => scope.postMessage(text));
    const waiting = queue ?? [];
    queue = undefined;
    for (const text of waiting) forward(text);
  })
  .catch((error) => {
    failed = true;
    queue = undefined;
    // Throw outside the promise: it becomes the worker's `error` event,
    // which the page side turns into a failed bridge.
    setTimeout(() => {
      throw error;
    });
  });

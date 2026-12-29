// Runs inside the Web Worker. Loads the core as WebAssembly and passes text through.
import init, { WasmBridge } from "#heem-bridge-wasm";

// Only the worker globals used here.
const scope = self as unknown as {
  postMessage(
    message:
      | string
      | { failed: string; error: string }
      | { tabStorage: string },
  ): void;
  addEventListener(
    type: "message",
    listener: (event: MessageEvent) => void,
  ): void;
};

let core: WasmBridge | undefined;
// Text that arrives before the core exists waits here, in order.
let queue: string[] | undefined = [];
// The page's first message: `{ init: { tabStorage, page } }`. Undefined until it comes.
let tabStorage: string | null | undefined;
let isAdminPanel = false;
let wasmReady = false;

function forward(text: string) {
  core?.send(text).catch((error) => {
    console.error("bridge worker: send failed", error);
    // Tell the page which message failed, so it can reject the request.
    scope.postMessage({ failed: text, error: String(error) });
  });
}

// Set when init failed: nothing is queued or forwarded any more.
let failed = false;

// The core starts once the wasm is loaded and the page's init message is in.
function start() {
  if (!wasmReady || tabStorage === undefined || core || failed) return;
  core = new WasmBridge(
    (text) => scope.postMessage(text),
    tabStorage,
    (text) => scope.postMessage({ tabStorage: text }),
    isAdminPanel,
  );
  const waiting = queue ?? [];
  queue = undefined;
  for (const text of waiting) forward(text);
}

scope.addEventListener("message", (event) => {
  if (failed) return;
  const data: unknown = event.data;
  if (typeof data === "string") {
    if (queue) queue.push(data);
    else forward(data);
  } else if (typeof data === "object" && data !== null && "init" in data) {
    const given = (data as { init?: { tabStorage?: unknown; page?: unknown } })
      .init;
    const kept = given?.tabStorage;
    tabStorage = typeof kept === "string" ? kept : null;
    isAdminPanel = given?.page === "admin_panel";
    start();
  }
});

init()
  .then(() => {
    wasmReady = true;
    start();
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

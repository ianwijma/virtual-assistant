// Runs inside the Web Worker. Loads the core as WebAssembly and passes text through.
import init, { WasmBridge } from "#heem-bridge-wasm";

// Only the worker globals used here.
const scope = self as unknown as {
  postMessage(text: string): void;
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
  });
}

scope.addEventListener("message", (event) => {
  if (typeof event.data !== "string") return;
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
    console.error("bridge worker: init failed", error);
  });

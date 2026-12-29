// Runs inside the Web Worker of the admin panel, whose core keeps its state
// only for the tab. The page's first message is `{ init: { tabStorage } }`.
import init, { WasmBridge } from "#heem-bridge-wasm";
import { postToPage, runCore } from "./worker-core";

runCore(init, (first) => {
  const kept = (first as { tabStorage?: unknown } | undefined)?.tabStorage;
  return new WasmBridge(
    postToPage,
    typeof kept === "string" ? kept : null,
    (text) => postToPage({ tabStorage: text }),
  );
});

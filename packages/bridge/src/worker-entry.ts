// Runs inside the Web Worker of a page whose core keeps its state only for the
// tab: the admin panel, and the web app until it can be set up. The page's
// first message is `{ init: { tabStorage, page } }`.
import init, { WasmBridge } from "#heem-bridge-wasm";
import { postToPage, runCore } from "./worker-core";

runCore(init, (first) => {
  const given = first as { tabStorage?: unknown; page?: unknown } | undefined;
  const kept = given?.tabStorage;
  return new WasmBridge(
    postToPage,
    typeof kept === "string" ? kept : null,
    (text) => postToPage({ tabStorage: text }),
    given?.page === "admin_panel",
  );
});

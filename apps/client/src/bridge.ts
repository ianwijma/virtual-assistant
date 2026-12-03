import { type Bridge, createBridge, referenceConversation } from "@heem/bridge";
import { createTauriBridge } from "@heem/bridge/tauri";
import { createFakeCoreTransport } from "./fakeCore";

/** The Tauri bridge inside the app, a fake core in a browser. */
export function openBridge(): Bridge {
  if ("__TAURI_INTERNALS__" in window) return createTauriBridge();
  return createBridge(createFakeCoreTransport(referenceConversation));
}

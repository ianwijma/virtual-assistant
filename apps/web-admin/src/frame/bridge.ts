import { type Bridge, createBridge } from "@heem/bridge";
import { createFakeServerTransport } from "../setup/fakeServer";

/**
 * The bridge to the server. A mock server by default. When the page is served
 * by a real server (build flag `VITE_HEEM_SERVER=1`), the core built for the
 * browser runs in a worker, as in `packages/bridge/demo`. The worker is
 * loaded only then, so the mock needs no wasm bundle.
 */
export async function openBridge(): Promise<Bridge> {
  if (import.meta.env.VITE_HEEM_SERVER === "1") {
    const { createWorkerBridge } = await import("@heem/bridge/worker");
    // Not a literal `new URL(...)`: Vite would bundle the worker, and its wasm
    // module is only there once the core is built. The real-server build
    // still has to put the worker where this path points.
    const workerPath = "/heem-bridge-worker.js";
    return createWorkerBridge(
      new Worker(/* @vite-ignore */ workerPath, { type: "module" }),
    );
  }
  return createBridge(createFakeServerTransport());
}

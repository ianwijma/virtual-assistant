import { type Bridge, createBridge } from "@heem/bridge";

/**
 * The bridge to the server. The dev server and the tests (`import.meta.env.DEV`)
 * use a mock server. The built panel talks to the real server: the core built
 * for the browser runs in a worker, as in `packages/bridge/demo`. Vite drops
 * the branch that is not used, so a build holds no mock and a dev run needs no
 * wasm bundle.
 */
export async function openBridge(): Promise<Bridge> {
  if (import.meta.env.DEV) {
    const { createFakeServerTransport } = await import("../setup/fakeServer");
    return createBridge(createFakeServerTransport({ keepTab: true }));
  }
  const { createWorkerBridge } = await import("@heem/bridge/worker");
  // Not a literal `new URL(...)`: Vite would bundle the worker, and its wasm
  // module is only there once the core is built. The build still has to put
  // the worker where this path points.
  const workerPath = "/heem-bridge-worker.js";
  return createWorkerBridge(
    new Worker(/* @vite-ignore */ workerPath, { type: "module" }),
    "admin_panel",
  );
}

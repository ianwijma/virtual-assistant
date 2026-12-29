import { type Bridge, createBridge } from "./bridge";
import type { Capabilities, DeviceCopySaveFailure } from "./types/protocol";
import { workerTransport } from "./worker-transport";

/** What the core of the web app starts with. */
export interface SavedCopyStart {
  /** The database in this browser that holds the saved copy. */
  databaseName: string;
  /** What this device tells the server it can do. */
  capabilities: Capabilities;
}

/** Why the saved copy could not be opened. */
export interface SavedCopyOpenFailure {
  reason: DeviceCopySaveFailure;
  /** The same in words, for a log. */
  message: string;
}

/**
 * Page side of the web app's bridge. The core runs in `worker`, made from
 * `saved-copy-worker-entry`, and keeps the saved copy in this browser. It takes
 * the copy from an older tab.
 *
 * When the copy can not be opened, `onOpenFailed` is told and the bridge is
 * dead. A save that fails later is the message `device_copy.save_failed`.
 */
export function createSavedCopyBridge(
  worker: Worker,
  start: SavedCopyStart,
  onOpenFailed: (failure: SavedCopyOpenFailure) => void,
): Bridge {
  return createBridge(
    workerTransport(worker, start, (notice) => {
      if (typeof notice.openFailed === "object" && notice.openFailed !== null) {
        onOpenFailed(notice.openFailed as SavedCopyOpenFailure);
      }
    }),
  );
}

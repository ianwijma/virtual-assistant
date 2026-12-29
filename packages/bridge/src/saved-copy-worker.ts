import { type Bridge, createBridge } from "./bridge";
import { type CoreSound, coreSoundOf } from "./core-sound";
import type { Capabilities, DeviceCopySaveFailure } from "./types/protocol";
import { workerTransport } from "./worker-transport";

/** What the core of the web app starts with. */
export interface SavedCopyStart {
  /** The database in this browser that holds the saved copy. */
  databaseName: string;
  /** What this device tells the server it can do. */
  capabilities: Capabilities;
}

/** The first message to a worker that only clears the saved copy. */
export interface SavedCopyClear {
  /** The database in this browser that holds the saved copy. */
  clear: string;
}

/** Why the saved copy could not be opened. */
export interface SavedCopyOpenFailure {
  reason: DeviceCopySaveFailure;
  /** The same in words, for a log. */
  message: string;
}

/** Why the saved copy could not be cleared. */
export class SavedCopyClearFailure extends Error {
  constructor(
    /** `other` too when a paused tab holds a copy that can only be deleted as a
     * whole. It works once that tab is closed. */
    readonly reason: DeviceCopySaveFailure,
    message: string,
  ) {
    super(message);
    this.name = "SavedCopyClearFailure";
  }
}

/**
 * What the server answered to this device's own `devices.revoke`. It is
 * `unanswered` from each sign-in on, and from when such a removal is sent.
 */
export type OwnRemovalAnswer =
  | "unanswered"
  | "removed"
  | "refused"
  | "confirmation_needed";

/** What the core tells beside the messages of the bridge. */
export interface SavedCopyNotices {
  /**
   * Another person signed in on a browser that held somebody's copy. That copy
   * is cleared, and the new sign-in is stored. The bridge says nothing more:
   * load the page anew.
   */
  onStartAgain?: () => void;
  /**
   * The same, but the browser did not store that. The new sign-in is lost, and
   * the bridge says nothing more: the person signs in again on a new page.
   */
  onStartAgainFailed?: (failure: { reason: DeviceCopySaveFailure }) => void;
  onOwnRemoval?: (answer: OwnRemovalAnswer) => void;
}

function isObject(value: unknown): value is object {
  return typeof value === "object" && value !== null;
}

/** The bridge of the web app, whose core can also carry sound. */
export interface SavedCopyBridge extends Bridge {
  sound: CoreSound;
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
  notices: SavedCopyNotices = {},
): SavedCopyBridge {
  const bridge = createBridge(
    workerTransport(worker, start, (notice) => {
      if (isObject(notice.openFailed)) {
        onOpenFailed(notice.openFailed as SavedCopyOpenFailure);
      } else if (notice.startAgain === true) {
        notices.onStartAgain?.();
      } else if (isObject(notice.startAgainFailed)) {
        notices.onStartAgainFailed?.(
          notice.startAgainFailed as { reason: DeviceCopySaveFailure },
        );
      } else if (typeof notice.ownRemoval === "string") {
        notices.onOwnRemoval?.(notice.ownRemoval as OwnRemovalAnswer);
      }
    }),
  );
  return { ...bridge, sound: coreSoundOf(worker) };
}

/**
 * Clear the saved copy of this browser, for a reset, a sign-out or a damaged
 * copy. `worker` is a new one, made from `saved-copy-worker-entry`; it is ended
 * after this. The copy is taken from every tab that has it, also from this
 * page's own bridge, so close that one first.
 *
 * Resolves once the browser stored that nothing is left. Rejects with a
 * `SavedCopyClearFailure`.
 */
export function clearSavedCopy(
  worker: Worker,
  databaseName: string,
): Promise<void> {
  const cleared = new Promise<void>((resolve, reject) => {
    worker.addEventListener("message", ({ data }: MessageEvent) => {
      if (!isObject(data)) return;
      if ("cleared" in data) resolve();
      if ("clearFailed" in data) {
        const { reason, message } = data.clearFailed as SavedCopyOpenFailure;
        reject(new SavedCopyClearFailure(reason, message));
      }
    });
    const onBroken = (event: Event) => {
      const why = (event as Partial<ErrorEvent>).message;
      reject(new SavedCopyClearFailure("other", why || "the worker broke"));
    };
    worker.addEventListener("error", onBroken);
    worker.addEventListener("messageerror", onBroken);
    worker.postMessage({
      init: { clear: databaseName } satisfies SavedCopyClear,
    });
  });
  return cleared.finally(() => worker.terminate());
}

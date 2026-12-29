// The update of the desktop client itself, behind a small interface, and an
// in-memory fake for a plain browser and the tests.

export type AppRelease = {
  version: string;
  publishedAt: string;
  changes: string[];
};

export type AppUpgrade =
  | { kind: "none" }
  | { kind: "downloading"; receivedBytes: number; totalBytes: number }
  | { kind: "waitingForPassword" }
  | { kind: "installing" }
  | { kind: "restarting" }
  | { kind: "failed" };

/** Mirrors `AppUpdateStatus` of the desktop. */
export type AppUpdateStatus = {
  /** Goes up with every status: one with a lower number is older. */
  revision: number;
  /** A development build and an app from elsewhere do not update themselves. */
  supported: boolean;
  installedVersion: string;
  releaseCandidatesAllowed: boolean;
  lastCheckedAt: string | null;
  checking: boolean;
  checkFailed: boolean;
  offered: null | {
    version: string;
    packageBytes: number;
    /** Every release after the installed one, the newest first. */
    releases: AppRelease[];
  };
  upgrade: AppUpgrade;
};

export interface AppUpdateApi {
  read(): Promise<AppUpdateStatus>;
  check(): Promise<void>;
  allowReleaseCandidates(allowed: boolean): Promise<void>;
  startUpgrade(version: string): Promise<void>;
  cancelUpgrade(): Promise<void>;
  /** From the settings window: the launcher comes up on the update screen. */
  openUpdateScreen(): Promise<void>;
  /** The whole status, on every change. */
  onStatus(
    callback: (status: AppUpdateStatus) => void,
    onSubscribed?: () => void,
  ): () => void;
  /** The launcher is asked for the update screen. */
  onOpenUpdateScreen(callback: () => void): () => void;
}

/** A made-up offer, for the fake and the pictures. */
export const fakeOffer: NonNullable<AppUpdateStatus["offered"]> = {
  version: "0.0.1-rc.7",
  packageBytes: 23_000_000,
  releases: [
    {
      version: "0.0.1-rc.7",
      publishedAt: "2026-12-29T10:00:00Z",
      changes: [
        "The settings have a window of their own, and Heem's icon opens the launcher",
        "Launcher: lists, chats, timers and the timeline open in it",
        "Bug reports are complete and easy to make",
        "A digest email: what a person missed, every hour or every day",
        "Better sound for every voice",
        "The desktop listens on after an answer",
      ],
    },
    {
      version: "0.0.1-rc.6",
      publishedAt: "2026-12-28T10:00:00Z",
      changes: [
        "Share a list with a chosen person",
        "The assistant gets a window of its own, in three sizes",
        "Search the web and tell the weather",
        "The bar shows that the assistant hears you, and the app starts at login",
        "Phone: alarms that ring",
      ],
    },
  ],
};

/**
 * `?update=` in a browser: `ready`, `downloading`, `password`, `installing`,
 * `restarting`, `failed`, `gone` (nothing newer) or `unsupported`. Without it
 * nothing newer was found.
 */
export function appUpdateFromUrl(search: string): Partial<AppUpdateStatus> {
  const offered = fakeOffer;
  switch (new URLSearchParams(search).get("update")) {
    case "ready":
      return { offered };
    case "downloading":
      return {
        offered,
        upgrade: {
          kind: "downloading",
          receivedBytes: 14_000_000,
          totalBytes: offered.packageBytes,
        },
      };
    case "password":
      return { offered, upgrade: { kind: "waitingForPassword" } };
    case "installing":
      return { offered, upgrade: { kind: "installing" } };
    case "restarting":
      return { offered, upgrade: { kind: "restarting" } };
    case "failed":
      return { offered, upgrade: { kind: "failed" } };
    case "unsupported":
      return { supported: false };
    default:
      return {};
  }
}

/** In memory, for a browser. `change` stands in for what the desktop finds. */
export function fakeAppUpdateApi(
  start: Partial<AppUpdateStatus> = {},
): AppUpdateApi & { change(part: Partial<AppUpdateStatus>): void } {
  let status: AppUpdateStatus = {
    revision: 0,
    supported: true,
    installedVersion: "0.0.1-rc.5",
    releaseCandidatesAllowed: true,
    lastCheckedAt: new Date(Date.now() - 12 * 60_000).toISOString(),
    checking: false,
    checkFailed: false,
    offered: null,
    upgrade: { kind: "none" },
    ...start,
  };
  const listeners = new Set<(status: AppUpdateStatus) => void>();
  const openListeners = new Set<() => void>();
  const change = (part: Partial<AppUpdateStatus>) => {
    status = { ...status, revision: status.revision + 1, ...part };
    for (const listener of listeners) listener(status);
  };
  return {
    change,
    read: async () => status,
    check: async () =>
      change({ lastCheckedAt: new Date().toISOString(), checkFailed: false }),
    allowReleaseCandidates: async (releaseCandidatesAllowed) =>
      change({ releaseCandidatesAllowed }),
    startUpgrade: async () =>
      change({
        upgrade: {
          kind: "downloading",
          receivedBytes: 0,
          totalBytes: status.offered?.packageBytes ?? 0,
        },
      }),
    cancelUpgrade: async () => change({ upgrade: { kind: "none" } }),
    openUpdateScreen: async () => {
      for (const listener of openListeners) listener();
    },
    onStatus(callback, onSubscribed) {
      listeners.add(callback);
      onSubscribed?.();
      return () => listeners.delete(callback);
    },
    onOpenUpdateScreen(callback) {
      openListeners.add(callback);
      return () => openListeners.delete(callback);
    },
  };
}

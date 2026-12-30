// The test page: the web app's bridge and nothing else. A test sends any bridge
// message through it, and reads every message that came back.
import {
  clearSavedCopy,
  createSavedCopyBridge,
  type SavedCopyOpenFailure,
} from "../src/saved-copy-worker";
import type { Envelope, Messages } from "../src/types/protocol";
import {
  type PauseMoment,
  type PauseRequest,
  RUNNING,
  STANDING_STILL,
} from "./worker-pause";

export const DATABASE_NAME = "heem-test-copy";

const ANSWER_WAIT_MS = 15_000;

declare global {
  interface Window {
    savedCopy: {
      send(type: string, body: unknown): void;
      /** Send, and wait for the answer. It fails when none comes. */
      ask(type: string, body: unknown): Promise<Envelope>;
      /** Every message of the core, oldest first. */
      received: Envelope[];
      openFailures: SavedCopyOpenFailure[];
      /** The times at which the worker ran, see worker.ts. */
      pulses: number[];
      /** The address of every WebSocket the worker opened, see worker.ts. */
      socketAddresses: string[];
      /**
       * Make the worker stand still, at this moment after everything that was
       * sent to it before. Gives the time once it does.
       */
      pauseWorker(moment: PauseMoment): Promise<number>;
      /** Let the worker go on. Gives the time just before that. */
      wakeWorker(): number;
      /** Whether the browser has stored a database block with this text in it. */
      hasStored(text: string): Promise<boolean>;
      /** What the browser's stores hold, to explain a failure. */
      describeStores(): Promise<StoresSummary>;
      /** Take a block out of the middle of the stored database. */
      damage(): Promise<void>;
      /** Keep files next to the database until the browser takes no more. */
      fillStorage(): Promise<void>;
      /** Clear the copy with a worker of its own. */
      clear(): Promise<void>;
    };
  }
}

interface StoresSummary {
  sizeInBytes: unknown;
  blockCount: number;
  /** The first number, counted from 0, that has no block. */
  firstMissingBlock: number;
  /** Larger than the first missing one when there is a gap. */
  lastBlock: unknown;
  holderCount: number;
}

const received: Envelope[] = [];
const openFailures: SavedCopyOpenFailure[] = [];
const pulses: number[] = [];
const socketAddresses: string[] = [];

const worker = new Worker(new URL("./worker.ts", import.meta.url), {
  type: "module",
});
worker.addEventListener("message", ({ data }) => {
  if (typeof data?.pulseAt === "number") pulses.push(data.pulseAt);
  if (typeof data?.socketAddress === "string") {
    socketAddresses.push(data.socketAddress);
  }
});
// The bridge is dead after one. The test reads the console.
worker.addEventListener("error", ({ message, filename, lineno }) => {
  console.error(`error in the worker: ${message} (${filename}:${lineno})`);
});

export const bridge = createSavedCopyBridge(
  worker,
  {
    databaseName: DATABASE_NAME,
    capabilities: { screen: true, text_input: true },
  },
  (failure) => {
    console.error("the saved copy did not open:", failure.message);
    openFailures.push(failure);
  },
);
bridge.subscribe((envelope) => received.push(envelope));

const workerState = new Int32Array(new SharedArrayBuffer(4));

async function pauseWorker(moment: PauseMoment): Promise<number> {
  worker.postMessage({ workerState, moment } satisfies PauseRequest);
  while (Atomics.load(workerState, 0) !== STANDING_STILL) {
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
  return Date.now();
}

function wakeWorker(): number {
  const wokenAt = Date.now();
  Atomics.store(workerState, 0, RUNNING);
  Atomics.notify(workerState, 0);
  return wokenAt;
}

function answerOf<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

async function hasStored(text: string): Promise<boolean> {
  // Opening one that is not there would make an empty one, before the core does.
  const databases = await indexedDB.databases();
  if (!databases.some(({ name }) => name === DATABASE_NAME)) return false;
  const database = await answerOf(indexedDB.open(DATABASE_NAME));
  try {
    const blocks = await answerOf<Uint8Array[]>(
      database
        .transaction("database_blocks")
        .objectStore("database_blocks")
        .getAll(),
    );
    const decoder = new TextDecoder("latin1");
    return blocks.some((block) => decoder.decode(block).includes(text));
  } finally {
    database.close();
  }
}

async function describeStores(): Promise<StoresSummary> {
  const database = await answerOf(indexedDB.open(DATABASE_NAME));
  try {
    const transaction = database.transaction([
      "database_size",
      "database_blocks",
      "database_holder",
    ]);
    const [sizeInBytes, blockNumbers, holderCount] = await Promise.all([
      answerOf(transaction.objectStore("database_size").get("size_in_bytes")),
      answerOf(transaction.objectStore("database_blocks").getAllKeys()),
      answerOf(transaction.objectStore("database_holder").count()),
    ]);
    const gap = blockNumbers.findIndex((number, index) => number !== index);
    return {
      sizeInBytes,
      blockCount: blockNumbers.length,
      firstMissingBlock: gap === -1 ? blockNumbers.length : gap,
      lastBlock: blockNumbers.at(-1),
      holderCount,
    };
  } finally {
    database.close();
  }
}

async function damage(): Promise<void> {
  const database = await answerOf(indexedDB.open(DATABASE_NAME));
  try {
    const transaction = database.transaction("database_blocks", "readwrite");
    await answerOf(transaction.objectStore("database_blocks").delete(1));
    await new Promise<void>((resolve, reject) => {
      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  } finally {
    database.close();
  }
}

/** Random, since Firefox makes what it stores smaller where it can. */
function randomFile(size: number): Uint8Array {
  const content = new Uint8Array(size);
  // The browser gives this many at a time.
  for (let start = 0; start < size; start += 65_536) {
    crypto.getRandomValues(content.subarray(start, start + 65_536));
  }
  return content;
}

async function fillStorage(): Promise<void> {
  const database = await answerOf(indexedDB.open(DATABASE_NAME));
  /** Whether there was room for it. */
  const keepFile = (name: string, size: number) =>
    new Promise<boolean>((resolve, reject) => {
      let transaction = database.transaction("kept_files", "readwrite");
      // After a write for which there was no room, the next one in Firefox may
      // only delete. It does that once (`begin_transaction` in the core).
      if (transaction.mode !== "readwrite") {
        transaction.abort();
        transaction = database.transaction("kept_files", "readwrite");
      }
      transaction.oncomplete = () => resolve(true);
      transaction.onabort = () => {
        const { error } = transaction;
        if (error?.name === "QuotaExceededError") resolve(false);
        else reject(error);
      };
      transaction
        .objectStore("kept_files")
        .put(randomFile(size), ["figures", name]);
    });
  try {
    for (let size = 1024 * 1024; size >= 1024; size /= 4) {
      for (let count = 0; await keepFile(`${size}-${count}`, size); count++) {
        if (count === 100) throw new Error("the storage does not fill up");
      }
    }
  } finally {
    database.close();
  }
}

function clear(): Promise<void> {
  const clearing = new Worker(new URL("./worker.ts", import.meta.url), {
    type: "module",
  });
  return clearSavedCopy(clearing, DATABASE_NAME);
}

window.savedCopy = {
  damage,
  fillStorage,
  clear,
  send: (type, body) => {
    bridge.send(type as keyof Messages, body as never);
  },
  ask: (type, body) =>
    Promise.race([
      bridge.request(type as keyof Messages, body as never),
      new Promise<never>((_, reject) => {
        const noAnswer = () => reject(new Error(`no answer came to ${type}`));
        setTimeout(noAnswer, ANSWER_WAIT_MS);
      }),
    ]),
  received,
  openFailures,
  pulses,
  socketAddresses,
  pauseWorker,
  wakeWorker,
  hasStored,
  describeStores,
};

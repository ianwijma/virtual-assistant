// The test page: the web app's bridge and nothing else. A test sends any bridge
// message through it, and reads every message that came back.
import {
  createSavedCopyBridge,
  type SavedCopyOpenFailure,
} from "../src/saved-copy-worker";
import type { Envelope, Messages } from "../src/types/protocol";

export const DATABASE_NAME = "heem-test-copy";

declare global {
  interface Window {
    savedCopy: {
      send(type: string, body: unknown): void;
      /** Every message of the core, oldest first. */
      received: Envelope[];
      openFailures: SavedCopyOpenFailure[];
      /** Whether the browser has stored a database block with this text in it. */
      hasStored(text: string): Promise<boolean>;
    };
  }
}

const received: Envelope[] = [];
const openFailures: SavedCopyOpenFailure[] = [];

const bridge = createSavedCopyBridge(
  new Worker(new URL("../src/saved-copy-worker-entry.ts", import.meta.url), {
    type: "module",
  }),
  {
    databaseName: DATABASE_NAME,
    capabilities: { screen: true, text_input: true },
  },
  (failure) => openFailures.push(failure),
);
bridge.subscribe((envelope) => received.push(envelope));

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

window.savedCopy = {
  send: (type, body) => {
    bridge.send(type as keyof Messages, body as never);
  },
  received,
  openFailures,
  hasStored,
};

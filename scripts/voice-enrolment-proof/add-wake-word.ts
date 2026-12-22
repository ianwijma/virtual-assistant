/// <reference types="node" />
// Adds a second wake phrase to the first assistant, as the admin device of
// proof-setup.ts. A person who has a voice recorded is then told that one
// wake word is new, and the "new wake word" card and page show.
//
//   bun add-wake-word.ts <https-port> <admin-file> <phrase>
import { readFileSync } from "node:fs";

const [httpsPort, adminFile, phrase] = process.argv.slice(2);
if (!phrase) {
  throw new Error("usage: add-wake-word.ts <https-port> <admin-file> <phrase>");
}
const admin = JSON.parse(readFileSync(adminFile, "utf8")) as {
  credential: string;
};

type Body = Record<string, unknown>;
type Envelope = { type: string; id: number; re?: number; body: Body };
const socket = new WebSocket(`wss://localhost:${httpsPort}/connection`, {
  tls: { rejectUnauthorized: false },
} as unknown as string[]);
const inbox: Envelope[] = [];
await new Promise<void>((resolve, reject) => {
  socket.onopen = () => resolve();
  socket.onerror = (event) =>
    reject(new Error(`socket error ${String(event)}`));
});
socket.onmessage = (event) => {
  if (typeof event.data === "string") inbox.push(JSON.parse(event.data));
};
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
let next = 1;
async function ask(type: string, body: Body, answer: string): Promise<Body> {
  const id = next++;
  socket.send(JSON.stringify({ type, id, body }));
  const end = Date.now() + 30_000;
  while (Date.now() < end) {
    const at = inbox.findIndex((message) => message.re === id);
    if (at >= 0) {
      const [message] = inbox.splice(at, 1);
      if (message.type !== answer) {
        throw new Error(`${type}: wanted ${answer}, got ${message.type}`);
      }
      return message.body;
    }
    await sleep(50);
  }
  throw new Error(`${type}: no answer`);
}

await ask(
  "session.hello",
  {
    version: { major: 1, minor: 0 },
    app_version: "proof",
    credential: admin.credential,
    capabilities: {},
  },
  "session.welcome",
);
const listed = (await ask("assistants.list", {}, "assistants.listed")) as {
  assistants: Body[];
};
const { assistant, ...record } = listed.assistants[0];
const wakePhrases = record.wake_phrases as Body[];
await ask(
  "assistants.change",
  {
    assistant,
    draft: {
      ...record,
      wake_phrases: [...wakePhrases, { spellings: [phrase] }],
    },
  },
  "assistants.changed",
);
console.log(
  `[add-wake-word] assistant ${String(assistant)} also wakes on "${phrase}"`,
);
socket.close();

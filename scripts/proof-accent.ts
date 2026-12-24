/// <reference types="node" />
// The admin side of the accent proof: the admin device that proof-setup.ts
// kept (PROOF_ADMIN_FILE) reads and writes the setting "accent" over the
// WebSocket, the way the admin panel's Appearance page does.
//
//   bun scripts/proof-accent.ts <https-port> <admin-file> read household
//   bun scripts/proof-accent.ts <https-port> <admin-file> read device <device-id>
//   bun scripts/proof-accent.ts <https-port> <admin-file> household <accent-name>
//       the household's accent: tide, ember, aurora, moss, blossom, cherry or graphite.
import { readFileSync } from "node:fs";

const [httpsPort, adminFile, mode, argument, argumentTwo] =
  process.argv.slice(2);
if (!adminFile || !mode || !argument)
  throw new Error(
    "usage: proof-accent.ts <https-port> <admin-file> read household | read device <device-id> | household <accent-name>",
  );
const admin = JSON.parse(readFileSync(adminFile, "utf8")) as {
  credential: string;
};

type Body = Record<string, unknown>;
type Envelope = { type: string; id: number; re?: number; body: Body };

const socket = new WebSocket(`wss://localhost:${httpsPort}/connection`, {
  tls: { rejectUnauthorized: false },
} as unknown as string[]);
const inbox: Envelope[] = [];
let next = 1;
await new Promise<void>((resolve, reject) => {
  socket.onopen = () => resolve();
  socket.onerror = (event) =>
    reject(new Error(`socket error ${String(event)}`));
});
socket.onmessage = (event) => {
  if (typeof event.data === "string") inbox.push(JSON.parse(event.data));
};
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function ask(type: string, body: Body, answer: string): Promise<Body> {
  const id = next++;
  socket.send(JSON.stringify({ type, id, body }));
  const end = Date.now() + 30_000;
  while (Date.now() < end) {
    const at = inbox.findIndex((m) => m.re === id);
    if (at >= 0) {
      const [message] = inbox.splice(at, 1);
      if (message.type !== answer) {
        throw new Error(
          `${type}: wanted ${answer}, got ${message.type} ${JSON.stringify(message.body)}`,
        );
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

if (mode === "read") {
  const owner =
    argument === "device"
      ? { type: "device", device: argumentTwo }
      : { type: "household" };
  const stored = await ask(
    "settings.read",
    { owner, setting_keys: ["accent"] },
    "settings.values",
  );
  console.log(`[proof-accent] ${argument}: ${JSON.stringify(stored)}`);
} else if (mode === "household") {
  const written = await ask(
    "settings.write",
    {
      owner: { type: "household" },
      values: [{ setting_key: "accent", value: { accent_name: argument } }],
    },
    "settings.written",
  );
  console.log(`[proof-accent] household: ${JSON.stringify(written)}`);
  if ((written as { denied?: unknown[] }).denied?.length) process.exitCode = 4;
} else {
  throw new Error(`unknown mode ${mode}`);
}
socket.close();

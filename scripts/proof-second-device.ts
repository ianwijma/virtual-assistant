/// <reference types="node" />
// The "second device" of the desktop screens proof: the admin device that
// proof-setup.ts kept (PROOF_ADMIN_FILE), driven over the WebSocket.
//
//   bun scripts/proof-second-device.ts <https-port> <admin-file> timer [label]
//       sync.push of a timer.set (a 10 minute timer) to the household log.
//   bun scripts/proof-second-device.ts <https-port> <admin-file> follow [seconds]
//       follow the household and the admin's own log; print every
//       setting.changed event, as one JSON line, until the time is up
//       (default 120 seconds).
import { readFileSync } from "node:fs";

const [httpsPort, adminFile, mode, argument] = process.argv.slice(2);
if (!adminFile || (mode !== "timer" && mode !== "follow"))
  throw new Error(
    "usage: proof-second-device.ts <https-port> <admin-file> timer [label] | follow [seconds]",
  );
const admin = JSON.parse(readFileSync(adminFile, "utf8")) as {
  credential: string;
  device: string;
  person?: string;
};

type Body = Record<string, unknown>;
type Envelope = { type: string; id: number; re?: number; body: Body };
type LogEvent = { seq: number; kind: string; record_key?: string; data: Body };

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

if (mode === "timer") {
  const timerId = `proof-${Date.now()}`;
  const result = await ask(
    "sync.push",
    {
      changes: [
        {
          change: `proof-change-${timerId}`,
          log: "household",
          record_key: `timer:${timerId}`,
          kind: "timer.set",
          data: {
            timer_id: timerId,
            kind: "timer",
            label: argument ?? "Proof timer",
            set_by: admin.person,
            set_on: admin.device,
            duration_ms: 600_000,
            repeat_days: [],
            started_at: Date.now(),
          },
        },
      ],
    },
    "sync.push_result",
  );
  console.log(`[second-device] timer ${timerId}: ${JSON.stringify(result)}`);
  socket.close();
} else {
  const logs: unknown[] = ["household"];
  if (admin.person) logs.push({ person: admin.person });
  socket.send(
    JSON.stringify({
      type: "sync.follow",
      id: next++,
      body: { from: logs.map((log) => ({ log, after: 0 })) },
    }),
  );
  console.log("[second-device] following; waiting for setting.changed");
  const until = Date.now() + Number(argument ?? 120) * 1000;
  while (Date.now() < until) {
    const message = inbox.shift();
    if (!message) {
      await sleep(100);
      continue;
    }
    if (message.type !== "sync.events") continue;
    for (const event of (message.body.events ?? []) as LogEvent[]) {
      if (event.kind === "setting.changed")
        console.log(`[second-device] setting.changed ${JSON.stringify(event)}`);
    }
  }
  socket.close();
}

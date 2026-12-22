/// <reference types="node" />
// The "room" of the voice enrolment proof: a household device (a tablet in a
// room) that is only a protocol client, with no screen. A personal device
// always takes the person who signed in as the speaker of a request, so only
// a household device shows whether the server recognised a voice or took it
// for a guest (the joined voice test does the same, see
// apps/client/src-tauri/src/voice/joined_tests.rs). The server's side is real:
// its speech engines, its speaker match and its summoning log. Only the
// device is a script.
//
//   bun room-device.ts <https-port> <admin-file> <room-file> register
//       Registers the room as a household device, approves it with the admin
//       device of proof-setup.ts, and keeps its credential in <room-file>.
//   bun room-device.ts <https-port> <admin-file> <room-file> say <wav>...
//       Signs the room in, plays the clips one after the other as the
//       microphone (16 kHz, mono, 16-bit, one 20 ms frame at a time, in real
//       time), then listens for LISTEN seconds (default 25) and prints every
//       message of the server as `[room] <ms> <type> <body>`. The last line
//       is `[room] result: recognised <person>`, `[room] result: guest` or
//       `[room] result: none`.
import { readFileSync, writeFileSync } from "node:fs";

const [httpsPort, adminFile, roomFile, mode, ...clips] = process.argv.slice(2);
if (!roomFile || (mode !== "register" && mode !== "say")) {
  throw new Error(
    "usage: room-device.ts <https-port> <admin-file> <room-file> register | say <wav>...",
  );
}

type Body = Record<string, unknown>;
type Envelope = { type: string; id?: number; re?: number; body: Body };

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const started = Date.now();

/** A connection that keeps what the server sends, by message. */
async function connect() {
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
  let next = 1;
  /** Sends a message and waits for the answer that has the wanted type. */
  const ask = async (type: string, body: Body, answer: string) => {
    const id = next++;
    socket.send(JSON.stringify({ type, id, body }));
    const end = Date.now() + 30_000;
    while (Date.now() < end) {
      const at = inbox.findIndex((message) => message.re === id);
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
  };
  /** Waits for a message the server sends of its own. */
  const waitFor = async (type: string, seconds: number) => {
    const end = Date.now() + seconds * 1000;
    while (Date.now() < end) {
      const at = inbox.findIndex((message) => message.type === type);
      if (at >= 0) return inbox.splice(at, 1)[0].body;
      await sleep(100);
    }
    throw new Error(`no ${type} within ${seconds} s`);
  };
  return { socket, inbox, ask, waitFor };
}

const capabilities = {
  screen: true,
  text_input: true,
  microphone: true,
  speaker: true,
};
const hello = (credential?: string) => ({
  version: { major: 1, minor: 0 },
  app_version: "proof",
  ...(credential ? { credential } : {}),
  capabilities,
});

/** The samples of a 16 kHz, mono, 16-bit PCM WAV. */
function readWav(path: string): Int16Array {
  const wav = readFileSync(path);
  let at = 12;
  let format = "";
  while (at + 8 <= wav.length) {
    const id = wav.toString("ascii", at, at + 4);
    const size = wav.readUInt32LE(at + 4);
    if (id === "fmt ") {
      format = `${wav.readUInt16LE(at + 8)}/${wav.readUInt16LE(at + 10)}/${wav.readUInt32LE(at + 12)}/${wav.readUInt16LE(at + 22)}`;
    }
    if (id === "data") {
      if (format !== "1/1/16000/16") {
        throw new Error(
          `${path}: want PCM/mono/16000/16 bit, got ${format} (format/channels/rate/bits)`,
        );
      }
      const body = wav.subarray(at + 8, at + 8 + size);
      const samples = new Int16Array(Math.floor(body.length / 2));
      for (let i = 0; i < samples.length; i++)
        samples[i] = body.readInt16LE(i * 2);
      return samples;
    }
    at += 8 + size + (size % 2);
  }
  throw new Error(`${path}: no data chunk`);
}

if (mode === "register") {
  const admin = JSON.parse(readFileSync(adminFile, "utf8")) as {
    credential: string;
  };
  const room = await connect();
  await room.ask("session.hello", hello(), "session.welcome");
  await room.ask(
    "signin.register",
    {
      kind: "household",
      form: "tablet",
      name: "Proof room",
      room: "Proof room",
      capabilities,
    },
    "signin.waiting",
  );
  console.log("[room] registered, waiting for approval");
  const approver = await connect();
  await approver.ask(
    "session.hello",
    hello(admin.credential),
    "session.welcome",
  );
  const waiting = (await approver.ask(
    "devices.list_waiting",
    {},
    "devices.waiting_list",
  )) as { devices: { device: string; name: string }[] };
  const mine = waiting.devices.find((device) => device.name === "Proof room");
  if (!mine) throw new Error("the room is not in the waiting list");
  await approver.ask(
    "devices.approve",
    { device: mine.device },
    "devices.done",
  );
  const granted = await room.waitFor("signin.granted", 30);
  writeFileSync(roomFile, JSON.stringify(granted));
  console.log(`[room] approved: device ${String(granted.device)}`);
  room.socket.close();
  approver.socket.close();
} else {
  const kept = JSON.parse(readFileSync(roomFile, "utf8")) as {
    credential: string;
  };
  if (clips.length === 0) throw new Error("say: name at least one WAV");
  const listenSeconds = Number(process.env.LISTEN ?? "25");
  const room = await connect();
  await room.ask("session.hello", hello(kept.credential), "session.welcome");
  // The server's own messages, as they come (not the answers to a request).
  let result = "none";
  const seen = new Set<Envelope>();
  const report = () => {
    for (const message of room.inbox) {
      if (seen.has(message)) continue;
      seen.add(message);
      console.log(
        `[room] ${Date.now() - started} ${message.type} ${JSON.stringify(message.body)}`,
      );
      if (message.type === "speaker.recognised")
        result = `recognised ${String(message.body.person)}`;
      if (message.type === "speaker.guest") result = "guest";
    }
  };
  const ticker = setInterval(report, 100);
  await sleep(1000);

  // One 20 ms frame every 20 ms, on a clock that does not drift.
  const frameSamples = 320;
  let due = Date.now();
  const sendSamples = async (samples: Int16Array) => {
    for (let at = 0; at < samples.length; at += frameSamples) {
      const frame = Buffer.alloc(frameSamples * 2);
      for (let i = 0; i < frameSamples; i++) {
        frame.writeInt16LE(samples[at + i] ?? 0, i * 2);
      }
      room.socket.send(frame);
      due += 20;
      await sleep(Math.max(0, due - Date.now()));
    }
  };
  for (const clip of clips) {
    console.log(`[room] ${Date.now() - started} playing ${clip}`);
    await sendSamples(readWav(clip));
    await sendSamples(new Int16Array(16000 * 0.3)); // a breath between clips
  }
  // Silence after the last clip, so the server hears the speech end.
  await sendSamples(new Int16Array(16000 * 2));
  console.log(`[room] ${Date.now() - started} clips played; listening`);
  const end = Date.now() + listenSeconds * 1000;
  while (Date.now() < end && result === "none") {
    // The silence keeps coming, so the server does not see the device gone.
    await sendSamples(new Int16Array(16000 * 0.5));
  }
  // Give the rest of the answer a moment after the decision.
  await sleep(2000);
  clearInterval(ticker);
  report();
  console.log(`[room] result: ${result}`);
  room.socket.close();
}

/// <reference types="node" />
// The admin side of the household tablet proof: the admin device that
// proof-setup.ts kept (PROOF_ADMIN_FILE), driven over the WebSocket.
//
//   bun scripts/proof-tablet.ts <https-port> <admin-file> approve <device-name>
//       wait for the waiting device of that name and approve it; prints its id.
//   bun scripts/proof-tablet.ts <https-port> <admin-file> bytime <device-id>
//       the device's setting light_and_dark: time_of_day (the hours are then
//       set on the tablet, in its settings).
//   bun scripts/proof-tablet.ts <https-port> <admin-file> nighthours <device-id> <HH:MM from> <HH:MM to>
//       the night hours written through the admin connection (night_screen is kept).
//   bun scripts/proof-tablet.ts <https-port> <admin-file> hours <device-id>
//       the night hours the server holds for the device: "<from> <to>".
//   bun scripts/proof-tablet.ts <https-port> <admin-file> wallpaper <device-id> [gallery-name]
//       a gallery with one generated PNG, assigned to the device.
//   bun scripts/proof-tablet.ts <https-port> <admin-file> enrol <wav>
//       the admin person's voice: the wav as 5 wake recordings and 5 sentences.
import { readFileSync } from "node:fs";
import { deflateSync } from "node:zlib";

const [httpsPort, adminFile, mode, argument, argumentTwo] =
  process.argv.slice(2);
if (!adminFile || !mode)
  throw new Error(
    "usage: proof-tablet.ts <https-port> <admin-file> approve <name> | bytime <device-id> | wallpaper <device-id> | enrol <wav>",
  );
const admin = JSON.parse(readFileSync(adminFile, "utf8")) as {
  credential: string;
  device: string;
  person?: string;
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
  const end = Date.now() + 60_000;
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
    capabilities:
      mode === "glance" ? { idle_screen: true, always_on: true } : {},
  },
  "session.welcome",
);

/** A PNG of a diagonal gradient with a bright sun, so the wallpaper is plain to see. */
function makePng(width: number, height: number): Buffer {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (bytes: Buffer) => {
    let c = 0xffffffff;
    for (const byte of bytes) c = crcTable[(c ^ byte) & 255] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (kind: string, data: Buffer) => {
    const head = Buffer.alloc(4);
    head.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(kind, "ascii"), data]);
    const tail = Buffer.alloc(4);
    tail.writeUInt32BE(crc(body));
    return Buffer.concat([head, body, tail]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8; // bit depth
  header[9] = 2; // RGB
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) {
    const row = y * (width * 3 + 1);
    for (let x = 0; x < width; x++) {
      const t = (x / width + y / height) / 2;
      const sun =
        Math.hypot(x - width * 0.78, y - height * 0.3) < height * 0.12;
      raw[row + 1 + x * 3] = sun ? 255 : Math.round(30 + 190 * t);
      raw[row + 2 + x * 3] = sun ? 214 : Math.round(120 - 60 * t);
      raw[row + 3 + x * 3] = sun ? 90 : Math.round(170 + 40 * (1 - t));
    }
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/** The samples of a 16-bit mono 16 kHz WAV, as 20 ms frames of 320 samples. */
function framesOfWav(path: string): { samples: number[] }[] {
  const wav = readFileSync(path);
  let at = 12;
  let pcm = Buffer.alloc(0);
  while (at + 8 <= wav.length) {
    const id = wav.toString("ascii", at, at + 4);
    const size = wav.readUInt32LE(at + 4);
    if (id === "data") {
      pcm = wav.subarray(at + 8, at + 8 + size);
      break;
    }
    at += 8 + size + (size % 2);
  }
  const frames: { samples: number[] }[] = [];
  for (let from = 0; from < pcm.length; from += 640) {
    const samples: number[] = [];
    for (let i = 0; i < 320; i++) {
      const position = from + i * 2;
      samples.push(position + 1 < pcm.length ? pcm.readInt16LE(position) : 0);
    }
    frames.push({ samples });
  }
  return frames;
}

if (mode === "approve") {
  const end = Date.now() + 900_000;
  for (;;) {
    const waiting = (await ask(
      "devices.list_waiting",
      {},
      "devices.waiting_list",
    )) as {
      devices: { device: string; name: string }[];
    };
    const found = waiting.devices.find((d) => d.name === argument);
    if (found) {
      await ask("devices.approve", { device: found.device }, "devices.done");
      console.log(`[proof-tablet] approved ${found.device}`);
      break;
    }
    if (Date.now() > end)
      throw new Error(`no waiting device named ${argument}`);
    await sleep(1000);
  }
} else if (mode === "glance") {
  // What the server sends an idle screen: a second connection of the admin
  // device that says it has an idle screen. Prints every glance.bars message.
  const until = Date.now() + Number(argument ?? 10) * 1000;
  while (Date.now() < until) {
    const message = inbox.shift();
    if (!message) {
      await sleep(100);
      continue;
    }
    if (message.type === "glance.bars")
      console.log(`[proof-tablet] glance.bars ${JSON.stringify(message.body)}`);
  }
} else if (mode === "name") {
  // The admin person's name, so the chip reads a name and not "Someone".
  await ask(
    "people.set_name",
    { person: admin.person, name: argument },
    "people.changed",
  );
  console.log(`[proof-tablet] the admin person is named ${argument}`);
} else if (mode === "bytime") {
  // Only the admin may set light_and_dark; the night hours are set on the
  // tablet itself, in its settings.
  const written = await ask(
    "settings.write",
    {
      owner: { type: "device", device: argument },
      values: [{ setting_key: "light_and_dark", value: "time_of_day" }],
    },
    "settings.written",
  );
  console.log(`[proof-tablet] by time: ${JSON.stringify(written)}`);
} else if (mode === "nighthours") {
  // The same comfort setting the tablet's Settings saves, written through the
  // admin connection: night_screen keeps the value the tablet has, with the
  // hours <from> (argumentTwo) and <to> (argumentThree) in it.
  const [from, to] = [argumentTwo, process.argv[7]];
  if (!argument || !from || !to)
    throw new Error("usage: nighthours <device-id> <HH:MM from> <HH:MM to>");
  const stored = (await ask(
    "settings.read",
    { owner: { type: "device", device: argument } },
    "settings.values",
  )) as { values: { setting_key: string; value: unknown }[] };
  const current = stored.values.find(
    (one) => one.setting_key === "night_screen",
  )?.value;
  const night = {
    night_screen: "clock",
    ...(current && typeof current === "object" ? current : {}),
    night_starts_at: from,
    night_ends_at: to,
  };
  const written = await ask(
    "settings.write",
    {
      owner: { type: "device", device: argument },
      values: [{ setting_key: "night_screen", value: night }],
    },
    "settings.written",
  );
  console.log(`[proof-tablet] night hours: ${JSON.stringify(written)}`);
  if ((written as { denied?: unknown[] }).denied?.length) process.exitCode = 4;
} else if (mode === "hours") {
  // The night hours the server holds for the device, as the tablet saved them:
  // prints "<starts> <ends>" and exits 3 when either is missing.
  const stored = (await ask(
    "settings.read",
    { owner: { type: "device", device: argument } },
    "settings.values",
  )) as { values: { setting_key: string; value: unknown }[] };
  const night = stored.values.find((one) => one.setting_key === "night_screen")
    ?.value as { night_starts_at?: string; night_ends_at?: string } | undefined;
  if (!night?.night_starts_at || !night?.night_ends_at) {
    console.log(`[proof-tablet] hours: not saved ${JSON.stringify(night)}`);
    process.exitCode = 3;
  } else {
    console.log(`${night.night_starts_at} ${night.night_ends_at}`);
  }
} else if (mode === "wallpaper") {
  const saved = (await ask(
    "wallpapers.gallery_save",
    {
      gallery_name: argumentTwo ?? "Proof wallpapers",
      change_every_minutes: 60,
      members_may_add: false,
    },
    "wallpapers.gallery_saved",
  )) as { gallery_id: string };
  const response = await fetch(
    `https://localhost:${httpsPort}/wallpapers/galleries/${saved.gallery_id}/pictures`,
    {
      method: "POST",
      headers: {
        authorization: `Bearer ${admin.credential}`,
        "content-type": "image/png",
      },
      body: makePng(1280, 800),
      tls: { rejectUnauthorized: false },
    } as RequestInit,
  );
  if (!response.ok)
    throw new Error(
      `picture upload: ${response.status} ${await response.text()}`,
    );
  await ask(
    "wallpapers.assign",
    { gallery_id: saved.gallery_id, device_id: argument },
    "wallpapers.assigned",
  );
  console.log(
    `[proof-tablet] gallery ${saved.gallery_id} assigned to ${argument}`,
  );
} else if (mode === "enrol") {
  const frames = framesOfWav(argument);
  const recordings = [
    ...Array.from({ length: 5 }, () => ({
      kind: { kind: "wake_word", phrase: "nightfall" },
      frames,
    })),
    ...Array.from({ length: 5 }, (_, index) => ({
      kind: { kind: "sentence", index },
      frames,
    })),
  ];
  const id = next++;
  socket.send(
    JSON.stringify({ type: "enrolment.submit", id, body: { recordings } }),
  );
  const end = Date.now() + 120_000;
  for (;;) {
    const at = inbox.findIndex((m) => m.re === id);
    if (at >= 0) {
      const [message] = inbox.splice(at, 1);
      console.log(
        `[proof-tablet] enrol: ${message.type} ${JSON.stringify(message.body)}`,
      );
      if (message.type !== "enrolment.done") process.exitCode = 2;
      break;
    }
    if (Date.now() > end) throw new Error("enrolment: no answer");
    await sleep(100);
  }
} else {
  throw new Error(`unknown mode ${mode}`);
}
socket.close();

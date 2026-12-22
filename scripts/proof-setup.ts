/// <reference types="node" />
// First-run set-up of a real heem-server for the Android voice proof, over
// its WebSocket: mail account, first admin (a laptop-shaped device that is
// kept), household, the Ollama assistant, local speech, and the wake phrase
// "nightfall" (PROOF_WAKE_PHRASE changes it). The phone trusts the server on
// first use.
//
//   bun scripts/proof-setup.ts <https-port> <mail-sink-port> <mail-folder> <email>
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const [httpsPort, mailPort, mailFolder, email] = process.argv.slice(2);
// PROOF_WAKE_PHRASE: the assistant's wake phrase; "nightfall" when not set.
const wakePhrase = process.env.PROOF_WAKE_PHRASE ?? "nightfall";
// PROOF_WAKE_OTHER_SPELLING: a second spelling of the same wake phrase, for a
// second voice whose recordings do not say the first one.
const otherSpelling = process.env.PROOF_WAKE_OTHER_SPELLING;
if (!email)
  throw new Error(
    "usage: proof-setup.ts <https-port> <mail-port> <mail-folder> <email>",
  );

type Body = Record<string, unknown>;
type Envelope = { type: string; id: number; re?: number; body: Body };
// The server's own authority: this driver trusts it on first use too (Bun
// takes `tls` as a second argument).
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

async function codeFor(mailsBefore: number): Promise<string> {
  const end = Date.now() + 60_000;
  while (Date.now() < end) {
    const files = readdirSync(mailFolder).filter((f) => f.startsWith("mail-"));
    if (files.length > mailsBefore) {
      const mail = readFileSync(
        join(mailFolder, `mail-${files.length}.txt`),
        "utf8",
      );
      const code = mail.match(/sign-in code: (\d{6})/)?.[1];
      if (code) return code;
    }
    await sleep(100);
  }
  throw new Error("no mail with a code came");
}

const mailCount = () =>
  readdirSync(mailFolder).filter((f) => f.startsWith("mail-")).length;

await ask(
  "session.hello",
  { version: { major: 1, minor: 0 }, app_version: "proof", capabilities: {} },
  "session.welcome",
);
await ask(
  "setup.mail_account",
  {
    host: "127.0.0.1",
    port: Number(mailPort),
    security: "none",
    username: "",
    password: "",
    from_address: "heem@example.org",
  },
  "setup.saved",
);
const before = mailCount();
await ask("signin.email", { email }, "signin.code_sent");
await ask(
  "signin.code",
  { email, code: await codeFor(before) },
  "signin.accepted",
);
const granted = await ask(
  "signin.register",
  {
    kind: "personal",
    form: "desktop",
    name: "proof admin",
    capabilities: {},
  },
  "signin.granted",
);
// PROOF_ADMIN_FILE: keep the admin device's credential, so a second driver
// (proof-second-device.ts) can act as this device.
if (process.env.PROOF_ADMIN_FILE) {
  await Bun.write(
    process.env.PROOF_ADMIN_FILE,
    JSON.stringify({
      credential: granted.credential,
      device: granted.device,
      person: granted.person,
    }),
  );
}
await ask("setup.household", { household_name: "Proof" }, "setup.saved");
await ask(
  "setup.ai_provider",
  {
    assistant_name: "Heem",
    language: "en",
    provider_name: "ollama",
    model_name: "stub",
    api_key: "",
  },
  "setup.saved",
);
await ask(
  "setup.speech",
  {
    speech_to_text_provider: "local",
    text_to_speech_provider: "local",
    language: "en",
    voice: "en_US-ljspeech-medium",
  },
  "setup.saved",
);
const listed = (await ask("assistants.list", {}, "assistants.listed")) as {
  assistants: Body[];
};
const { assistant, ...record } = listed.assistants[0];
// PROOF_FIGURE (for example axolotl): the assistant shows that figure, so a
// device is sent its package. Without it the assistant has the sound wave.
const draft = {
  ...record,
  wake_phrases: [
    { spellings: [wakePhrase, ...(otherSpelling ? [otherSpelling] : [])] },
  ],
  ...(process.env.PROOF_FIGURE
    ? { figure: { figure_id: process.env.PROOF_FIGURE, choices: {} } }
    : {}),
};
await ask("assistants.change", { assistant, draft }, "assistants.changed");
console.log(
  `[proof-setup] done: assistant ${assistant} wakes on "${wakePhrase}"`,
);
socket.close();

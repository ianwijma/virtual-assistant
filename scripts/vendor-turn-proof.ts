/// <reference types="node" />
// Proof that an assistant runs a turn through a vendor tool (Claude Code or
// Codex), and that the tool calls one of our tools through the tool server.
// It drives a running real server over its WebSocket, as an admin:
//
//   1. shows the state of the vendor tools; installs and signs in the tool
//      you ask for when needed (you finish the sign-in in a browser);
//   2. puts the first assistant on that tool;
//   3. gives a made-up word to remember and asks to put an item with a random
//      name on the shopping list; prints the answer;
//   4. reads the lists back: that item on a list means the tool ran our tool;
//   5. asks the word back: an answer that names it means the second turn
//      recalled the word.
//   It exits non-zero when the item or the word is missing.
//
//   HEEM_SERVER=localhost:8443 HEEM_ADMIN_FILE=/path/admin.json \
//     HEEM_TOOL=claude_code HEEM_MODEL=sonnet bun scripts/vendor-turn-proof.ts
//
// HEEM_SERVER     host:port of the server's HTTPS listener (required)
// HEEM_ADMIN_FILE a JSON file with the admin device's `credential`; the file
//                 proof-setup.ts writes when PROOF_ADMIN_FILE is set (required)
// HEEM_TOOL       claude_code (default) or codex
// HEEM_MODEL      the model name (default: sonnet, or gpt-5-codex for codex)
import { readFileSync } from "node:fs";

const server = process.env.HEEM_SERVER;
const adminFile = process.env.HEEM_ADMIN_FILE;
if (!server || !adminFile)
  throw new Error(
    "usage: HEEM_SERVER=<host:port> HEEM_ADMIN_FILE=<admin.json> [HEEM_TOOL=claude_code|codex] [HEEM_MODEL=<model>] bun scripts/vendor-turn-proof.ts",
  );
const tool = process.env.HEEM_TOOL ?? "claude_code";
if (tool !== "claude_code" && tool !== "codex")
  throw new Error(`HEEM_TOOL must be claude_code or codex, not ${tool}`);
const model =
  process.env.HEEM_MODEL ?? (tool === "codex" ? "gpt-5-codex" : "sonnet");
const admin = JSON.parse(readFileSync(adminFile, "utf8")) as {
  credential: string;
};

type Body = Record<string, unknown>;
type Envelope = { type: string; id: number; re?: number; body: Body };
type ToolState = {
  tool_name: string;
  fixed_version: string;
  installed_version: string | null;
  install: { type: string; percent?: number; reason?: string };
  sign_in: {
    type: string;
    reason?: string;
    sign_in_attempt_id?: string;
    link?: string | null;
    user_code?: string | null;
    needs_pasted_code?: boolean;
  };
};

const log = (text: string) => console.log(`[vendor-turn-proof] ${text}`);
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

// The server's own authority: this driver trusts it on first use (Bun takes
// `tls` as a second argument).
const socket = new WebSocket(`wss://${server}/connection`, {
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

async function ask(
  type: string,
  body: Body,
  answer: string,
  seconds = 30,
): Promise<Body> {
  const id = next++;
  socket.send(JSON.stringify({ type, id, body }));
  const end = Date.now() + seconds * 1000;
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

async function toolStates(): Promise<ToolState[]> {
  const reply = await ask("vendor_tools.list", {}, "vendor_tools.states");
  return reply.tools as ToolState[];
}

const describe = (s: ToolState) =>
  `${s.tool_name}: installed ${s.installed_version ?? "no"} (fixed ${s.fixed_version}), install ${s.install.type}, sign-in ${s.sign_in.type}`;

async function untilState(
  done: (s: ToolState) => boolean,
  seconds: number,
  what: string,
): Promise<ToolState> {
  const end = Date.now() + seconds * 1000;
  while (Date.now() < end) {
    const state = (await toolStates()).find((s) => s.tool_name === tool);
    if (!state) throw new Error(`the server does not list ${tool}`);
    if (done(state)) return state;
    if (state.install.type === "failed")
      throw new Error(`install failed: ${state.install.reason}`);
    if (state.sign_in.type === "failed")
      throw new Error(`sign-in failed: ${state.sign_in.reason}`);
    await sleep(2000);
  }
  throw new Error(`timed out waiting for ${what}`);
}

// One typed message to the assistant. Returns what the assistant said: the
// assistant's lines of `voice.text`, until a line is done and nothing more
// follows for a while.
async function say(assistant: unknown, text: string): Promise<string> {
  inbox.length = 0;
  socket.send(
    JSON.stringify({
      type: "voice.typed",
      id: next++,
      body: { assistant, text },
    }),
  );
  const lines = new Map<number, string>();
  let doneAt = 0;
  const end = Date.now() + 240_000;
  while (Date.now() < end) {
    const message = inbox.shift();
    if (!message) {
      if (doneAt && Date.now() - doneAt > 3000) break;
      await sleep(100);
      continue;
    }
    if (message.type !== "voice.text" || message.body.from !== "assistant")
      continue;
    const line = Number(message.body.line);
    lines.set(line, (lines.get(line) ?? "") + String(message.body.append));
    if (message.body.done) doneAt = Date.now();
    else doneAt = 0;
  }
  if (!lines.size)
    throw new Error("the assistant said nothing within 4 minutes");
  return [...lines.values()].join("\n");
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

// 1. The vendor tools.
log("vendor tools:");
for (const state of await toolStates()) log(`  ${describe(state)}`);
let state = (await toolStates()).find((s) => s.tool_name === tool);
if (!state) throw new Error(`the server does not list ${tool}`);
if (state.install.type !== "installed") {
  log(`installing ${tool}...`);
  await ask("vendor_tools.install", { tool_name: tool }, "vendor_tools.state");
  state = await untilState(
    (s) => s.install.type === "installed",
    600,
    "the install",
  );
}
if (state.sign_in.type !== "signed_in") {
  log(`signing in ${tool}...`);
  await ask("vendor_tools.sign_in", { tool_name: tool }, "vendor_tools.state");
  let told = "";
  const end = Date.now() + 600_000;
  while (Date.now() < end) {
    state = (await toolStates()).find((s) => s.tool_name === tool) as ToolState;
    if (state.sign_in.type === "signed_in") break;
    if (state.sign_in.type === "failed")
      throw new Error(`sign-in failed: ${state.sign_in.reason}`);
    const waiting = state.sign_in;
    // The link can come a poll or two after the attempt: tell it once it is
    // there, on whichever poll that is.
    if (
      waiting.type === "waiting" &&
      (waiting.link || waiting.user_code) &&
      waiting.sign_in_attempt_id !== told
    ) {
      told = waiting.sign_in_attempt_id ?? "";
      log(`open ${waiting.link ?? "(no link)"}`);
      if (waiting.user_code) log(`and type the code ${waiting.user_code}`);
      if (waiting.needs_pasted_code) {
        const pasted = prompt("paste the code from the page:");
        if (pasted)
          await ask(
            "vendor_tools.sign_in_code",
            {
              tool_name: tool,
              sign_in_attempt_id: waiting.sign_in_attempt_id,
              pasted_code: pasted.trim(),
            },
            "vendor_tools.state",
          );
      }
    }
    await sleep(2000);
  }
  if (state.sign_in.type !== "signed_in")
    throw new Error("timed out waiting for the sign-in");
}
log(`ready: ${describe(state)}`);

// 2. The assistant on the tool.
const listed = (await ask("assistants.list", {}, "assistants.listed")) as {
  assistants: Body[];
};
const { assistant, ...record } = listed.assistants[0] ?? {};
if (!assistant) throw new Error("no assistant to talk to");
const modules = record.modules as { type: string; module_names?: string[] };
await ask(
  "assistants.change",
  {
    assistant,
    draft: {
      ...record,
      provider_name: tool,
      model_name: model,
      modules:
        modules.type === "named" && !modules.module_names?.includes("lists")
          ? {
              type: "named",
              module_names: [...(modules.module_names ?? []), "lists"],
            }
          : modules,
    },
  },
  "assistants.changed",
);
log(`assistant ${assistant} now runs on ${tool}, model ${model}`);

// Made at run time, so only this run can put them on a list or recall them.
const letters = (count: number) =>
  Array.from(
    { length: count },
    () => "bcdfghjklmnprstvz"[Math.floor(Math.random() * 17)],
  ).join("");
const item = `milk ${letters(6)}`;
const word = `${letters(3)}o${letters(3)}a`;

// 3. The first turn.
const question = `Remember the made-up word "${word}". Put "${item}" on the shopping list, then tell me what is on it.`;
log(`> ${question}`);
const answer = await say(assistant, question);
log(`< ${answer}`);

// 4. The list.
const lists = (await ask("lists.household_read", {}, "lists.household")) as {
  lists: { list_name: string; lines: { item_text: string }[] }[];
};
for (const list of lists.lists)
  log(
    `list ${list.list_name}: ${list.lines.map((l) => l.item_text).join(", ")}`,
  );
const added = lists.lists.some((list) =>
  list.lines.some((line) =>
    line.item_text.toLowerCase().includes(item.toLowerCase()),
  ),
);
log(
  added
    ? `PASS: "${item}" is on a list, so the tool ran our lists tool through the tool server`
    : `FAIL: "${item}" is on no list`,
);

// 5. The second turn recalls the word. This does not tell a resumed vendor
// session from a new one: a new one gets the word from our stored transcript.
const followUp = "Which made-up word did I ask you to remember?";
log(`> ${followUp}`);
const second = await say(assistant, followUp);
log(`< ${second}`);
const recalled = second.toLowerCase().includes(word);
log(
  recalled
    ? `PASS: the answer names "${word}", so the second turn recalled the word`
    : `FAIL: the answer does not name "${word}"`,
);

socket.close();
process.exit(added && recalled ? 0 : 1);

/// <reference types="node" />
// Admin commands for the vendor tools (Claude Code and Codex) of a running
// real server, over its WebSocket, as the admin device:
//
//   HEEM_SERVER=localhost:8443 HEEM_ADMIN_FILE=/path/admin.json \
//     bun scripts/vendor-tool-admin.ts <command> [arguments]
//
//   states                                   print the state of every tool
//   install <tool>                           install it and wait until done
//   sign-in <tool>                           start a sign-in and print what
//                                            the person has to do
//   sign-in-code <tool> <attempt id> <code>  hand back a code the person
//                                            pasted from the vendor's page
//   sign-in-cancel <tool> <attempt id>       stop a waiting sign-in
//
// <tool> is claude_code or codex. A started sign-in keeps waiting on the
// server after this script ends (15 minutes at most).
//
// HEEM_SERVER     host:port of the server's HTTPS listener (required)
// HEEM_ADMIN_FILE a JSON file with the admin device's `credential`; the file
//                 proof-setup.ts writes when PROOF_ADMIN_FILE is set (required)
import { readFileSync } from "node:fs";

const [command, tool, attempt, code] = process.argv.slice(2);
const server = process.env.HEEM_SERVER;
const adminFile = process.env.HEEM_ADMIN_FILE;
if (!server || !adminFile || !command)
  throw new Error(
    "usage: HEEM_SERVER=<host:port> HEEM_ADMIN_FILE=<admin.json> bun scripts/vendor-tool-admin.ts states | install <tool> | sign-in <tool> | sign-in-code <tool> <attempt id> <code> | sign-in-cancel <tool> <attempt id>",
  );
if (command !== "states" && tool !== "claude_code" && tool !== "codex")
  throw new Error("the tool must be claude_code or codex");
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

// Sends a message and returns the reply that answers it. A refusal is an error.
async function ask(
  type: string,
  body: Body,
  answer: string,
  seconds = 60,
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

function show(state: ToolState) {
  const { install, sign_in: signIn } = state;
  console.log(
    `${state.tool_name}: installed ${state.installed_version ?? "no"} (fixed ${state.fixed_version}), install ${install.type}${install.reason ? ` (${install.reason})` : ""}, sign-in ${signIn.type}${signIn.reason ? ` (${signIn.reason})` : ""}`,
  );
  if (signIn.type === "waiting") {
    console.log(`  attempt:      ${signIn.sign_in_attempt_id}`);
    console.log(`  link:         ${signIn.link ?? "(not shown yet)"}`);
    console.log(`  user code:    ${signIn.user_code ?? "(none)"}`);
    console.log(`  paste a code: ${signIn.needs_pasted_code ? "yes" : "no"}`);
  }
}

async function until(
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

if (command === "states") {
  for (const state of await toolStates()) show(state);
} else if (command === "install") {
  await ask("vendor_tools.install", { tool_name: tool }, "vendor_tools.state");
  show(
    await until((s) => s.install.type === "installed", 900, "the install"),
  );
} else if (command === "sign-in") {
  await ask("vendor_tools.sign_in", { tool_name: tool }, "vendor_tools.state");
  // The link and the code come a moment after the start.
  show(
    await until(
      (s) =>
        s.sign_in.type === "signed_in" ||
        (s.sign_in.type === "waiting" && !!s.sign_in.link),
      120,
      "the sign-in link",
    ),
  );
} else if (command === "sign-in-code") {
  if (!attempt || !code)
    throw new Error("sign-in-code needs <tool> <attempt id> <code>");
  await ask(
    "vendor_tools.sign_in_code",
    { tool_name: tool, sign_in_attempt_id: attempt, pasted_code: code.trim() },
    "vendor_tools.state",
  );
  show(
    await until(
      (s) => s.sign_in.type !== "waiting",
      60,
      "the sign-in to end",
    ),
  );
} else if (command === "sign-in-cancel") {
  if (!attempt) throw new Error("sign-in-cancel needs <tool> <attempt id>");
  await ask(
    "vendor_tools.sign_in_cancel",
    { tool_name: tool, sign_in_attempt_id: attempt },
    "vendor_tools.state",
  );
  await sleep(1000);
  for (const state of await toolStates()) show(state);
} else {
  throw new Error(`unknown command ${command}`);
}
socket.close();

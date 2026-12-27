/// <reference types="node" />
// The "second device" of the desktop screens proof: the admin device that
// proof-setup.ts kept (PROOF_ADMIN_FILE), driven over the WebSocket.
//
//   bun scripts/proof-second-device.ts <https-port> <admin-file> timer [label]
//       sync.push of a timer.set (a 10 minute timer) to the household log.
//   bun scripts/proof-second-device.ts <https-port> <admin-file> route <device-id>
//       a household routing rule that sends every notification of the admin's
//       person to that device. Without a rule a notification goes to the
//       person's phone only, and the desktop is not one. The server reads the
//       rule within a minute.
//   bun scripts/proof-second-device.ts <https-port> <admin-file> notify [text]
//       a typed turn (voice.typed) to the first assistant; the stub AI answers
//       the first turn by sending a notification to the admin's person.
//   bun scripts/proof-second-device.ts <https-port> <admin-file> follow [seconds]
//       follow the household and the admin's own log; print every
//       setting.changed event, as one JSON line, until the time is up
//       (default 120 seconds).
//   bun scripts/proof-second-device.ts <https-port> <admin-file> timer <label> <duration-ms>
//       the same timer.set with the given length (default 10 minutes).
//   bun scripts/proof-second-device.ts <https-port> <admin-file> timer <label> <duration-ms> <device-id>
//       the same, ringing on that device.
//   bun scripts/proof-second-device.ts <https-port> <admin-file> daily <label> <time> <device-id> <minute>
//       an alarm of every day on that device, first at that time (in
//       milliseconds since 1970), which is that minute of the household's day.
//   bun scripts/proof-second-device.ts <https-port> <admin-file> reminder <label> <time>
//       a reminder of the admin's person, due at that time (in milliseconds
//       since 1970).
//   bun scripts/proof-second-device.ts <https-port> <admin-file> list <name> <item>
//       sync.push of a list.created and one list.item_added (household log).
//   bun scripts/proof-second-device.ts <https-port> <admin-file> lists
//       read the household's lists (lists.household_read) and print them as
//       one JSON line, the way a second device sees them.
//   bun scripts/proof-second-device.ts <https-port> <admin-file> watch <seconds>
//       follow both logs and print every list.* and timer.* event as one
//       JSON line, and every notification message, until the time is up.
//   bun scripts/proof-second-device.ts <https-port> <admin-file> revoke <device-id>
//       the admin removes that device (devices.revoke).
import { readFileSync } from "node:fs";

const [
  httpsPort,
  adminFile,
  mode,
  argument,
  argumentTwo,
  argumentThree,
  argumentFour,
] = process.argv.slice(2);
if (
  !adminFile ||
  (mode !== "timer" &&
    mode !== "daily" &&
    mode !== "reminder" &&
    mode !== "follow" &&
    mode !== "route" &&
    mode !== "notify" &&
    mode !== "list" &&
    mode !== "lists" &&
    mode !== "watch" &&
    mode !== "commands" &&
    mode !== "revoke" &&
    mode !== "stop")
)
  throw new Error(
    "usage: proof-second-device.ts <https-port> <admin-file> timer [label] [duration-ms] | follow [seconds] | route <device-id> | notify [text] | list <name> <item> | lists | watch <seconds> | commands <seconds>",
  );
const admin = JSON.parse(readFileSync(adminFile, "utf8")) as {
  credential: string;
  device: string;
  person?: string;
};

type Body = Record<string, unknown>;
type Envelope = { type: string; id: number; re?: number; body: Body };
type LogEvent = {
  seq: number;
  kind: string;
  at?: number;
  record_key?: string;
  data: Body;
};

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

if (mode === "route") {
  const rule = {
    rule_id: "proof-desktop",
    owner: { type: "person", person: admin.person },
    what: "everything",
    when: "always",
    targets: [{ device: argument }],
    arrival: "sound",
  };
  const result = await ask(
    "sync.push",
    {
      changes: [
        {
          change: `proof-route-${Date.now()}`,
          log: "household",
          record_key: "setting/household/notification_routing_rules",
          kind: "setting.changed",
          data: {
            owner: "household",
            setting_key: "notification_routing_rules",
            value: [rule],
          },
        },
      ],
    },
    "sync.push_result",
  );
  console.log(`[second-device] route: ${JSON.stringify(result)}`);
  socket.close();
} else if (mode === "notify") {
  // A typed turn to the first assistant: the stub AI answers the first turn
  // with a notifications.send call (see scripts/stub-ollama.ts).
  const listed = (await ask("assistants.list", {}, "assistants.listed")) as {
    assistants: Body[];
  };
  const assistant = listed.assistants[0]?.assistant;
  if (!assistant) throw new Error("no assistant to talk to");
  socket.send(
    JSON.stringify({
      type: "voice.typed",
      id: next++,
      body: { assistant, text: argument ?? "send me a notification" },
    }),
  );
  console.log(`[second-device] typed turn sent to assistant ${assistant}`);
  // The turn has no answer of its own; give the server time to run it.
  await sleep(5000);
  socket.close();
} else if (mode === "timer" || mode === "daily") {
  const dailyFrom = mode === "daily" ? Number(argumentTwo) : undefined;
  // A timer id is a UUID.
  const timerId = crypto.randomUUID();
  const changeId = `proof-change-${timerId}`;
  const result = await ask(
    "sync.push",
    {
      changes: [
        {
          change: changeId,
          log: "household",
          record_key: `timer:${timerId}`,
          kind: "timer.set",
          data: {
            timer_id: timerId,
            label: argument ?? "Proof timer",
            set_by: admin.person,
            set_on: admin.device,
            ...(argumentThree ? { ring_on: argumentThree } : {}),
            ...(dailyFrom === undefined
              ? {
                  kind: "timer",
                  duration_ms: Number(argumentTwo ?? 600_000),
                  repeat_days: [],
                  started_at: Date.now(),
                }
              : {
                  kind: "alarm",
                  minute_of_day: Number(argumentFour),
                  repeat_days: [
                    "monday",
                    "tuesday",
                    "wednesday",
                    "thursday",
                    "friday",
                    "saturday",
                    "sunday",
                  ],
                  next_due_at: dailyFrom,
                }),
          },
        },
      ],
    },
    "sync.push_result",
  );
  console.log(`[second-device] timer ${timerId}: ${JSON.stringify(result)}`);
  // The exact change must be among the accepted ones, not just any answer.
  const accepted = (result.accepted ?? []) as { change: string }[];
  if (!accepted.some((a) => a.change === changeId))
    throw new Error(`the push of ${changeId} was not accepted`);
  console.log(`[second-device] accepted ${changeId}`);
  socket.close();
} else if (mode === "reminder") {
  const timerId = crypto.randomUUID();
  const due = new Date(Number(argumentTwo));
  const result = await ask(
    "sync.push",
    {
      changes: [
        {
          change: `proof-reminder-${timerId}`,
          log: { person: admin.person },
          record_key: `timer:${timerId}`,
          kind: "timer.set",
          data: {
            timer_id: timerId,
            kind: "reminder",
            label: argument ?? "Proof reminder",
            set_by: admin.person,
            set_on: admin.device,
            minute_of_day: due.getHours() * 60 + due.getMinutes(),
            repeat_days: [],
            // The moment itself, whatever time zone the household has.
            next_due_at: due.getTime(),
          },
        },
      ],
    },
    "sync.push_result",
  );
  if (((result.accepted ?? []) as unknown[]).length !== 1)
    throw new Error(`the reminder was not accepted: ${JSON.stringify(result)}`);
  console.log(`[second-device] reminder ${timerId}`);
  socket.close();
} else if (mode === "list") {
  const listId = crypto.randomUUID();
  const itemId = crypto.randomUUID();
  const changes = [
    {
      change: `proof-list-${listId}`,
      log: "household",
      record_key: `list:${listId}`,
      kind: "list.created",
      data: {
        list_id: listId,
        list_name: argument ?? "Shopping",
        list_kind: "checklist",
      },
    },
    {
      change: `proof-item-${itemId}`,
      log: "household",
      record_key: `list:${listId}/item:${itemId}`,
      kind: "list.item_added",
      data: {
        list_id: listId,
        item_id: itemId,
        item_text: argumentTwo ?? "Milk",
      },
    },
  ];
  const result = await ask("sync.push", { changes }, "sync.push_result");
  const accepted = (result.accepted ?? []) as { change: string }[];
  for (const change of changes) {
    if (!accepted.some((a) => a.change === change.change))
      throw new Error(`the push of ${change.change} was not accepted`);
  }
  console.log(`[second-device] list ${listId} ${argument} item ${itemId}`);
  socket.close();
} else if (mode === "stop") {
  // A person stops a ringing occurrence from this device (a phone, say).
  const timerId = argument ?? "";
  const changeId = `proof-stop-${timerId}-${Date.now()}`;
  const push = (basedOn?: number) =>
    ask(
      "sync.push",
      {
        changes: [
          {
            change: changeId,
            log: "household",
            record_key: `timer:${timerId}`,
            kind: "timer.stopped",
            based_on: basedOn,
            data: {
              timer_id: timerId,
              due_at: Number(argumentTwo),
              stopped_by_person: true,
            },
          },
        ],
      },
      "sync.push_result",
    );
  // This device holds no copy of the timer: the first try says which version it is at.
  let result = await push();
  const refused = (result.refused ?? []) as { version?: number }[];
  if (refused[0]?.version !== undefined)
    result = await push(refused[0].version);
  console.log(`[second-device] stop ${JSON.stringify(result)}`);
  const accepted = (result.accepted ?? []) as { change: string }[];
  if (!accepted.some((a) => a.change === changeId))
    throw new Error(`the stop ${changeId} was not accepted`);
  socket.close();
} else if (mode === "revoke") {
  // The proof reads the server's table for the outcome.
  socket.send(
    JSON.stringify({
      type: "devices.revoke",
      id: next++,
      body: { device: argument },
    }),
  );
  await sleep(2000);
  console.log(`[second-device] revoke sent for ${argument}`);
  socket.close();
} else if (mode === "lists") {
  const reply = await ask("lists.household_read", {}, "lists.household");
  console.log(`[second-device] lists ${JSON.stringify(reply)}`);
  socket.close();
} else if (mode === "commands") {
  // Listen, and print every device_control.command this device receives.
  // It must stay silent: the server sends a command to the device spoken to.
  const until = Date.now() + Number(argument ?? 30) * 1000;
  console.log(`[second-device] listening for commands; ready at ${Date.now()}`);
  let received = 0;
  const seen = (message: Envelope) => {
    if (message.type !== "device_control.command") return;
    received += 1;
    console.log(`[second-device] command ${JSON.stringify(message.body)}`);
  };
  inbox.forEach(seen);
  inbox.length = 0;
  while (Date.now() < until) {
    const message = inbox.shift();
    if (!message) {
      await sleep(100);
      continue;
    }
    seen(message);
  }
  console.log(`[second-device] commands received: ${received}`);
  socket.close();
} else if (mode === "watch") {
  const logs: unknown[] = ["household"];
  if (admin.person) logs.push({ person: admin.person });
  socket.send(
    JSON.stringify({
      type: "sync.follow",
      id: next++,
      body: { from: logs.map((log) => ({ log, after: 0 })) },
    }),
  );
  const until = Date.now() + Number(argument ?? 60) * 1000;
  console.log(`[second-device] watching; ready at ${Date.now()}`);
  while (Date.now() < until) {
    const message = inbox.shift();
    if (!message) {
      await sleep(100);
      continue;
    }
    if (message.type === "sync.events") {
      for (const event of (message.body.events ?? []) as LogEvent[]) {
        if (event.kind.startsWith("list.") || event.kind.startsWith("timer."))
          console.log(`[second-device] event ${JSON.stringify(event)}`);
      }
    } else if (message.type.startsWith("notification")) {
      // A ring notification reaches this device as a notification message.
      console.log(
        `[second-device] notification ${JSON.stringify({ type: message.type, at: Date.now(), body: message.body })}`,
      );
    }
  }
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
  // Only a change after this moment counts: the log is replayed from its start.
  const readyAt = Date.now();
  console.log(
    `[second-device] following; ready at ${readyAt}; waiting for setting.changed`,
  );
  const until = readyAt + Number(argument ?? 120) * 1000;
  while (Date.now() < until) {
    const message = inbox.shift();
    if (!message) {
      await sleep(100);
      continue;
    }
    if (message.type !== "sync.events") continue;
    for (const event of (message.body.events ?? []) as LogEvent[]) {
      if (event.kind === "setting.changed" && Number(event.at) >= readyAt)
        console.log(`[second-device] setting.changed ${JSON.stringify(event)}`);
    }
  }
  socket.close();
}

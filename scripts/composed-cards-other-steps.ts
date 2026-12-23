/// <reference types="node" />
// The steps of the composed cards drive for the other cards: a timer and a
// checklist by their real ids, an approval asked from Chat, the pickers, and
// the admin's preview of a member's feedback report, sent to a stand-in for
// GitHub.
import { Database } from "bun:sqlite";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { drawnCards, reply, say } from "./composed-cards-chat-steps";
import {
  bodyText,
  clause,
  click,
  clickAt,
  clickHandle,
  element,
  env,
  first,
  HTTPS_PORT,
  run,
  screenshot,
  sleep,
  waitFor,
  withDevice,
} from "./composed-cards-drive-tools";

const MEMBER_EMAIL = "member@example.org";
/** A line that may leave the house; it is this run's own, as the folder's name is. */
const KEPT_LINE = `first line to keep ${env("HEEM_PROOF_RUN").split(".").at(-1)}`;
/** A line of the member's app log that must not leave the house. */
const PRIVATE_LINE = "private-7f3a9c the alarm code is 4711";

const database = <T>(work: (db: Database) => T): T => {
  const db = new Database(join(env("SERVER_DATA"), "heem.db"), {
    readonly: true,
  });
  try {
    return work(db);
  } finally {
    db.close();
  }
};

const inLastCard = (xpath: string) =>
  waitFor(`${xpath} in the last card`, () =>
    first(`(//*[@role='group' and @aria-label='Card'])[last()]${xpath}`),
  );

const lastCard = async () => (await drawnCards()).at(-1);

/** Asks for a card and waits until it is there with these words in it. */
async function askFor(line: string, words: string, expected: string) {
  await click("Chat");
  const before = (await drawnCards()).length;
  await say(line);
  await reply(words);
  return waitFor(`a card with "${expected}"`, async () => {
    const cards = await drawnCards();
    return cards.length > before && cards.at(-1)?.text.includes(expected)
      ? cards.at(-1)
      : null;
  });
}

const press = async (label: string) =>
  clickHandle(
    await inLastCard(
      `//button[@aria-label='${label}' or normalize-space(.)='${label}']`,
    ),
  );

const answered = () =>
  waitFor("the card to be answered", async () =>
    (await lastCard())?.status === "Answered" ? true : null,
  );

/** The household's timers as the server holds them. */
const timers = () =>
  withDevice(async (ask) =>
    (
      (await ask("timers.household_read", {}, "timers.household")) as {
        timers: { timer: { label: string }; state: string }[];
      }
    ).timers.filter((one) => one.timer.label === "Tea"),
  );

const listEntries = () =>
  withDevice(async (ask) => {
    const { lists } = (await ask(
      "lists.household_read",
      {},
      "lists.household",
    )) as { lists: { list_name: string; lines: Record<string, unknown>[] }[] };
    return lists.find((list) => list.list_name === "Proof list")?.lines ?? [];
  });

const CARD = "[role=group][aria-label=Card]";

/** A pointer's touch on these words, in the last thing the selector finds. */
async function touch(selector: string, words: string) {
  const [x, y] = await waitFor(`"${words}" to touch`, () =>
    run<number[] | null>(
      `const [selector, words] = arguments;
       const holds = (node) => node.textContent.includes(words);
       const scope = [...document.querySelectorAll(selector)].at(-1);
       const found = scope && [...scope.querySelectorAll('*')].filter((node) =>
         holds(node) && ![...node.children].some(holds) && node.getClientRects().length).at(-1);
       if (!found) return null;
       found.scrollIntoView({ block: 'nearest' });
       const box = found.getBoundingClientRect();
       return [box.left + box.width / 2, box.top + box.height / 2];`,
      selector,
      words,
    ),
  );
  await clickAt(x, y);
}

/** A field of a thing the server holds, once it has this value. */
const until = <T>(what: string, check: () => Promise<T | null>) =>
  waitFor(what, check, 20);

async function householdSteps() {
  await clause(
    "a timer card by its real id: Pause and Resume work, also once answered",
    async () => {
      await askFor("set a tea timer", "Here is the timer.", "Tea");
      const made = await timers();
      if (made.length !== 1) throw new Error(`${made.length} tea timers`);
      const stateOf = async () => JSON.stringify((await timers())[0]);
      const running = await stateOf();
      await press("Pause");
      await until("the server to hold the pause", async () =>
        (await stateOf()) !== running ? true : null,
      );
      const paused = await stateOf();
      await press("Done");
      await answered();
      await press("Resume");
      await until("the server to hold the resume", async () =>
        (await stateOf()) !== paused ? true : null,
      );
      const card = await lastCard();
      return `paused on the server, then answered, then resumed; the card: ${card?.text.replace(/\s+/g, " ").slice(0, 80)}`;
    },
    "all-timer",
  );

  await clause(
    "a list card by its real id: a tick works, also once answered",
    async () => {
      await askFor("make a proof list", "Here is the list.", "Proof list");
      const before = JSON.stringify(await listEntries());
      if (!before.includes("Oat milk")) throw new Error(`the list: ${before}`);
      // The card shows the list's row; its lines are in the sheet it opens.
      const tick = async () => {
        await touch(CARD, "Proof list");
        await waitFor("the sheet", () => first("//*[@role='dialog']"));
        await sleep(1000);
        // The round tick stands before the line's words.
        const [x, y] = await waitFor("the line's tick", () =>
          run<number[] | null>(
            `const tick = document.querySelector('[role=dialog] input[type=checkbox], [role=dialog] [role=checkbox]');
             if (!tick) return null;
             const box = (tick.closest('label') ?? tick.parentElement).getBoundingClientRect();
             return [box.left + box.width / 2, box.top + box.height / 2];`,
          ),
        );
        await clickAt(x, y);
        await sleep(1000);
        await screenshot("all-list-sheet");
        await clickHandle(
          await waitFor("Close", () =>
            first("//*[@role='dialog']//button[@aria-label='Close']"),
          ),
        );
        await waitFor(
          "the sheet to close",
          async () => !(await first("//*[@role='dialog']")),
        );
      };
      await tick();
      await until("the server to hold the tick", async () =>
        JSON.stringify(await listEntries()) !== before ? true : null,
      );
      const ticked = JSON.stringify(await listEntries());
      await press("Done");
      await answered();
      await tick();
      await until("the server to hold the second tick", async () =>
        JSON.stringify(await listEntries()) !== ticked ? true : null,
      );
      return `ticked on the server: ${ticked.slice(0, 90)}; answered; unticked again`;
    },
    "all-list",
  );
}

type Said = { role: string; content: unknown };

/** How many distinct results of the clipboard search the model was given. */
function searchesRun(): number {
  const seen = new Set<string>();
  for (const line of readFileSync(env("REQUESTS_FILE"), "utf8").split("\n")) {
    if (!line) continue;
    for (const message of (JSON.parse(line) as { messages: Said[] }).messages) {
      const text = JSON.stringify(message.content);
      if (message.role !== "system" && text.includes("clipboard_items"))
        seen.add(text);
    }
  }
  return seen.size;
}

async function approvalStep() {
  await clause(
    "an approval asked from Chat: the prompt is in Chat, Approve runs the tool once",
    async () => {
      await click("Chat");
      const ran = searchesRun();
      await say("search my clipboard");
      const approve = "//button[normalize-space(.)='Approve']";
      await waitFor("the prompt in Chat", () =>
        first(`//*[@role='group' and @aria-label='Card']${approve}`),
      );
      await sleep(2000);
      // Every Approve on the screen: the card's only, no pop-up with its own.
      const buttons = await run<number>(
        `return [...document.querySelectorAll('button')].filter((button) =>
           button.textContent.trim() === 'Approve' && button.getClientRects().length).length;`,
      );
      await screenshot("all-approval-asked");
      if (buttons !== 1) throw new Error(`${buttons} Approve buttons shown`);
      if (searchesRun() !== ran) throw new Error("the tool ran before Approve");
      await clickHandle(await inLastCard(approve));
      await waitFor("the tool to run", async () => searchesRun() > ran, 60);
      await sleep(5000);
      if (searchesRun() !== ran + 1)
        throw new Error(`it ran ${searchesRun() - ran} times`);
      const card = (await lastCard())?.text.replace(/\s+/g, " ");
      await screenshot("all-approval-approved");
      if (!card?.includes("Approved"))
        throw new Error(`the card says: ${card}`);
      return `1 Approve button, in Chat; the tool ran once; the card says Approved`;
    },
    "all-approval-approved",
  );

  await clause("the approval's notification shows it as approved", async () => {
    const answers = database((db) =>
      db.query("SELECT * FROM notification_answers").all(),
    );
    const seen: string[] = [];
    for (const area of ["Overview", "Timeline"]) {
      await click(area);
      await sleep(1500);
      const words = (await bodyText()).replace(/\s+/g, " ");
      const row = words.match(/Heem asks.{0,100}/)?.[0];
      if (row?.includes("Approved")) return `on the ${area}: ${row}`;
      seen.push(`${area}: ${row ?? "no row"}`);
      await screenshot(`all-approval-${area.toLowerCase()}`);
    }
    throw new Error(
      `not said anywhere; ${seen.join(" | ")}; the server's answers: ${JSON.stringify(answers).slice(0, 120)}`,
    );
  });
}

// ---- A member of the household

const socketsUrl = () => `wss://localhost:${HTTPS_PORT}/connection`;

const ADMIN_NAME = "Ada Admin";
const MEMBER_NAME = "Mel Member";

/** Invites a member, names the two people, and files a report as the member. */
async function memberFilesReport() {
  const admin = JSON.parse(readFileSync(env("ADMIN_FILE"), "utf8")) as {
    person: string;
  };
  await withDevice(async (ask) => {
    const invited = await ask(
      "people.invite",
      { email: MEMBER_EMAIL, role: "member" },
      "people.invited",
    );
    // A person without a name is not a choice of the person picker.
    for (const [person, name] of [
      [admin.person, ADMIN_NAME],
      [invited.person, MEMBER_NAME],
    ])
      await ask("people.set_name", { person, name }, "people.changed");
  });
  const socket = new WebSocket(socketsUrl(), {
    tls: { rejectUnauthorized: false },
  } as unknown as string[]);
  const inbox: { type: string; re?: number; body: Record<string, unknown> }[] =
    [];
  await new Promise<void>((resolve, reject) => {
    socket.onopen = () => resolve();
    socket.onerror = () => reject(new Error("no connection to the server"));
  });
  socket.onmessage = (event) => inbox.push(JSON.parse(String(event.data)));
  // Closed also when a request fails: an open socket holds up the drive's end.
  try {
    await memberSignsInAndFiles(socket, inbox);
  } finally {
    socket.close();
  }
}

async function memberSignsInAndFiles(
  socket: WebSocket,
  inbox: { type: string; re?: number; body: Record<string, unknown> }[],
) {
  let next = 1;
  const ask = async (type: string, body: object, answer: string) => {
    const id = next++;
    socket.send(JSON.stringify({ type, id, body }));
    const message = await waitFor(answer, async () =>
      inbox.find((one) => one.re === id),
    );
    if (message.type !== answer)
      throw new Error(
        `${type}: ${message.type} ${JSON.stringify(message.body)}`,
      );
    return message.body;
  };
  const hello = {
    version: { major: 1, minor: 0 },
    app_version: "proof",
    capabilities: {},
  };
  await ask("session.hello", hello, "session.welcome");
  const folder = env("MAIL_DIR");
  const mails = () =>
    readdirSync(folder).filter((name) => name.startsWith("mail-"));
  const before = mails().length;
  await ask("signin.email", { email: MEMBER_EMAIL }, "signin.code_sent");
  const code = await waitFor("the member's mail", async () => {
    const count = mails().length;
    if (count <= before) return null;
    return readFileSync(join(folder, `mail-${count}.txt`), "utf8").match(
      /sign-in code: (\d{6})/,
    )?.[1];
  });
  await ask("signin.code", { email: MEMBER_EMAIL, code }, "signin.accepted");
  await ask(
    "signin.register",
    {
      kind: "personal",
      form: "desktop",
      name: "member laptop",
      capabilities: {},
    },
    "signin.granted",
  );
  // The report, filed on the same connection, as this member.
  await ask(
    "feedback.file",
    {
      kind: "bug_report",
      words: "The kitchen timer stays silent",
      app_version: "proof",
      platform: "linux",
      device_type: "Desktop",
      app_log_lines: [KEPT_LINE, PRIVATE_LINE, "last line to keep"],
    },
    "feedback.filed",
  );
}

/**
 * A report's notification is the household's, which goes to the admins' phones
 * only, unless a rule of the household names a desktop. The server reads its
 * rules once a minute; gives when the rule was made.
 */
async function routeToDesktop(): Promise<number> {
  const id = database(
    (db) =>
      db
        .query("SELECT device_id AS id FROM devices WHERE device_name = ?1")
        .get(env("DEVICE_NAME")) as { id: string },
  ).id;
  const rule = {
    rule_id: "proof-household-desktop",
    owner: { type: "household" },
    what: "everything",
    when: "always",
    targets: [{ device: id }],
    arrival: "sound",
  };
  const result = await withDevice((ask) =>
    ask(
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
    ),
  );
  if (!(result.accepted as unknown[] | undefined)?.length)
    throw new Error(`the rule was not taken: ${JSON.stringify(result)}`);
  return Date.now();
}

async function pickerStep() {
  await clause(
    "a person picker and a device picker: real choices, and the picked one comes back",
    async () => {
      const real = database((db) => ({
        people: db
          .query(
            "SELECT person_id AS id, person_name AS name FROM people WHERE removed_at IS NULL",
          )
          .all() as { id: string; name: string }[],
        devices: db
          .query(
            `SELECT device_id AS id, device_name AS name FROM devices
             WHERE person_id = (SELECT person_id FROM devices WHERE device_name = ?1)`,
          )
          .all(env("DEVICE_NAME")) as { id: string; name: string }[],
      }));
      const card = await askFor(
        "who and where",
        "Here are the choices.",
        "Send choice",
      );
      const missing = [...real.people, ...real.devices]
        .map((one) => one.name)
        .filter((name) => !card?.text.includes(name));
      if (missing.length)
        throw new Error(
          `missing: ${missing.join(", ")}; the card: ${card?.text.replace(/\s+/g, " ")}`,
        );
      const member = real.people.find((one) => one.name === MEMBER_NAME) as {
        id: string;
        name: string;
      };
      const device = real.devices.find(
        (one) => one.name !== env("DEVICE_NAME"),
      ) as { id: string; name: string };
      for (const name of [member.name, device.name]) {
        await touch(CARD, name);
        await sleep(500);
      }
      await screenshot("all-pickers-picked");
      await press("Send choice");
      await answered();
      const told = await waitFor("the model to be told", async () =>
        readFileSync(env("REQUESTS_FILE"), "utf8")
          .split("\n")
          .findLast((line) => line.includes("chose picked")),
      );
      const last = (JSON.parse(told) as { messages: Said[] }).messages.findLast(
        (message) => message.role === "user",
      );
      const entered = String(JSON.stringify(last?.content));
      // A picker gives back the chosen names, as its schema says.
      if (!entered.includes(member.name) || !entered.includes(device.name))
        throw new Error(`the model was told: ${entered}`);
      return `choices: ${[...real.people, ...real.devices].map((one) => one.name).join(", ")}; picked ${member.name} and ${device.name}, both names came back`;
    },
    "all-pickers",
  );
}

async function feedbackStep() {
  await clause(
    "a member's report: the admin takes a log line out, and GitHub never gets it",
    async () => {
      await withDevice((ask) =>
        ask(
          "feedback.set_token",
          { github_token: "not-a-real-token" },
          "feedback.token_saved",
        ),
      );
      await click("Overview");
      // The member's report was filed before the pickers; touch its item.
      await sleep(3000);
      if (!(await bodyText()).includes("Bug report from")) {
        const rows = database((db) =>
          db
            .query("SELECT * FROM notifications ORDER BY rowid DESC LIMIT 3")
            .all(),
        );
        throw new Error(
          `the Overview has no report; the server's notifications: ${JSON.stringify(rows).slice(0, 700)}`,
        );
      }
      // On the row where its words are drawn: far left of its Review button.
      const button = await waitFor("the report's row", () =>
        first("//button[normalize-space(.)='Review']"),
      );
      const [x, y] = await run<number[]>(
        `const box = arguments[0].getBoundingClientRect();
         return [box.left - 380, box.top + box.height / 2];`,
        element(button),
      );
      await clickAt(x, y);
      const preview = () => first("//*[@role='dialog']");
      const byTouch = await waitFor("the preview", preview, 6).then(
        () => true,
        () => false,
      );
      if (!byTouch) {
        await click("Review");
        await waitFor("the preview", preview);
      }
      await screenshot("all-feedback-preview");
      // The sheet shows a part of the logs; "Open" shows all of them.
      await click("Open");
      await waitFor("the private line", async () =>
        (await bodyText()).includes(PRIVATE_LINE),
      );
      await screenshot("all-feedback-logs");
      const remove = await waitFor("the line's remove button", () =>
        first(
          `//button[starts-with(@aria-label,'Remove line') and contains(@aria-label,'${PRIVATE_LINE}')]`,
        ),
      );
      await clickHandle(remove);
      await sleep(2000);
      await screenshot("all-feedback-removed");
      await click("Report"); // back from the logs
      await click("Create issue");
      const file = env("ISSUES_FILE");
      // This run's own report: it holds the line kept here.
      const posted = await waitFor("this run's issue to arrive", async () =>
        readFileSync(file, "utf8")
          .split("\n")
          .filter(Boolean)
          .map(
            (line) =>
              JSON.parse(line) as {
                method: string;
                pathname: string;
                text: string;
              },
          )
          .find((one) => one.method === "POST" && one.text.includes(KEPT_LINE)),
      );
      if (posted.text.includes("7f3a9c") || posted.text.includes("4711"))
        throw new Error("the removed line is in the body that arrived");
      return `opened by ${byTouch ? "a touch on the row" : "its Review button (a touch on the row did nothing)"}; POST ${posted.pathname} on the stand-in,${posted.text.length} characters: the kept lines are in it, the removed one is not`;
    },
    "all-feedback-sent",
  );
}

export async function otherCards() {
  // Nothing an earlier run left in the folder counts.
  writeFileSync(env("ISSUES_FILE"), "");
  const routed = await routeToDesktop();
  await householdSteps();
  await approvalStep();
  await clause("a member joins and files a bug report", async () => {
    await sleep(Math.max(0, routed + 65_000 - Date.now()));
    await memberFilesReport();
    return MEMBER_EMAIL;
  });
  await pickerStep();
  await feedbackStep();
}

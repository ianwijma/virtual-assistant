// A change to a list, made through the web app's core on a real server: it is
// stored in the browser first, waits there while home is away, also over a
// restart and in another tab, and arrives once home is back.
import { expect, type Page } from "@playwright/test";
import {
  startTestServer,
  type TestServer,
} from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import {
  ask,
  expectStored,
  inBrowser,
  openTab,
  pauseTab,
  received,
  send,
  test,
} from "./browser";
import { SERVER_PORT } from "./page-address";

const EMAIL = "ada@example.org";

const WITH_HOME = "tea, written with home";
const WITHOUT_HOME = "milk, written without home";
const IN_SECOND_TAB = "bread, written in a second tab";

async function expectConnected(tab: Page) {
  await expect
    .poll(() => received(tab, "session.welcome"), "the server's welcome")
    .not.toHaveLength(0);
}

/**
 * Send these messages to the server on a connection of their own, each after the
 * answer to the one before. Gives the types of the answers. The core of the web
 * app sends nothing but the sign-in until it is signed in, so the first set-up
 * goes this way, as it does from the admin panel. `signin.code` gets the code
 * that `mailedCode` gives.
 */
async function askServer(
  tab: Page,
  messages: { type: string; body: object }[],
  mailedCode: () => Promise<string>,
) {
  await tab.exposeFunction("mailedCode", mailedCode);
  return tab.evaluate(async (messages) => {
    const { mailedCode } = window as unknown as {
      mailedCode: () => Promise<string>;
    };
    const socket = new WebSocket(`wss://${location.host}/connection`);
    const answers: string[] = [];
    try {
      await new Promise<void>((resolve, reject) => {
        const sendNext = async () => {
          const message = messages[answers.length];
          if (!message) return resolve();
          const { type } = message;
          const body =
            type === "signin.code"
              ? { ...message.body, code: await mailedCode() }
              : message.body;
          socket.send(JSON.stringify({ type, id: answers.length + 1, body }));
        };
        socket.onopen = sendNext;
        socket.onmessage = ({ data }) => {
          if (typeof data !== "string") return;
          const { type, re } = JSON.parse(data);
          if (re !== answers.length + 1) return;
          answers.push(type);
          sendNext();
        };
        socket.onclose = () =>
          reject(new Error(`the server hung up after: ${answers.join(", ")}`));
      });
    } finally {
      socket.close();
    }
    return answers;
  }, messages);
}

/** The whole first set-up: the server signs in no web app before that. */
async function setUpHome(tab: Page, server: TestServer) {
  const address = "casa.invalid";
  const answers = await askServer(
    tab,
    [
      {
        type: "session.hello",
        body: {
          version: { major: 1, minor: 0 },
          app_version: "test",
          capabilities: { screen: true, text_input: true },
        },
      },
      {
        type: "setup.mail_account",
        body: {
          host: "127.0.0.1",
          port: server.mail.port,
          security: "none",
          username: "",
          password: "",
          from_address: "heem@example.org",
        },
      },
      {
        type: "setup.household",
        body: {
          household_name: "Casa Test",
          interface_language: "en",
          household_address: address,
          household_address_confirmed: true,
        },
      },
      // The first admin: only they may finish the set-up.
      { type: "signin.email", body: { email: EMAIL } },
      { type: "signin.code", body: { email: EMAIL } },
      {
        type: "setup.ai_provider",
        body: {
          assistant_name: "Heem",
          language: "en",
          provider_name: "openrouter",
          model_name: "",
          api_key: "sk-test-key",
          household_address: address,
        },
      },
    ],
    () => server.mail.codeTo(EMAIL, 0),
  );
  expect(answers).toEqual([
    "session.welcome",
    "setup.saved",
    "setup.saved",
    "signin.code_sent",
    "signin.accepted",
    "setup.saved",
  ]);
}

/** Sign this browser in as a web app of the person, with a mailed code. */
async function signIn(tab: Page, server: TestServer) {
  const mailsBefore = server.mail.countTo(EMAIL);
  await ask(tab, "signin.email", { email: EMAIL }, "signin.code_sent");
  const code = await server.mail.codeTo(EMAIL, mailsBefore);
  await ask(tab, "signin.code", { email: EMAIL, code }, "signin.accepted");
  await ask(
    tab,
    "signin.register",
    {
      kind: "personal",
      form: "web_app",
      name: "Browser",
      capabilities: { screen: true, text_input: true },
    },
    "signin.granted",
  );
}

async function addLine(tab: Page, listId: string, text: string) {
  const added = await ask(
    tab,
    "device_copy.list_item_add",
    { list_id: listId, item_text: text },
    "device_copy.list_saved",
  );
  expect(added).toMatchObject({ saved: true, list_id: listId });
}

/** The lines of the list as the copy has them. None: it has no such list. */
async function linesOf(tab: Page, listId: string) {
  const { lists } = await ask(
    tab,
    "device_copy.lists_read",
    {},
    "device_copy.lists",
  );
  return lists
    .find((list) => list.list_id === listId)
    ?.lines.map((line) => line.item_text);
}

/** What waits to be sent, as kinds of events, and what the server refused. */
async function outboxOf(tab: Page) {
  const state = await ask(
    tab,
    "device_copy.sync_state_read",
    {},
    "device_copy.sync_state",
  );
  return {
    waiting: state.waiting_changes.map((change) => change.event_kind),
    refused: state.refused_changes,
  };
}

/** The copy shows these lines, and so many of them still wait. */
async function expectLines(
  tab: Page,
  listId: string,
  lines: string[],
  waiting: number,
) {
  expect(await linesOf(tab, listId)).toEqual(lines);
  expect(await outboxOf(tab)).toEqual({
    waiting: Array(waiting).fill("list.item_added"),
    refused: [],
  });
}

/**
 * The server took every change, and its log has brought these lines: with
 * nothing in the outbox, the lines come from the log alone.
 */
async function expectAccepted(tab: Page, listId: string, lines: string[]) {
  await expect
    .poll(() => outboxOf(tab), "nothing waits any more")
    .toEqual({ waiting: [], refused: [] });
  await expect
    .poll(() => linesOf(tab, listId), "the lines the server sent")
    .toEqual(lines);
}

test("a change to a list waits in the browser until home is back", async ({
  browserType,
}) => {
  test.setTimeout(240_000);
  const server = await startTestServer({ httpsPort: SERVER_PORT });
  try {
    const listId = await inBrowser(browserType, async (context) => {
      const tab = await openTab(context);

      const listId =
        await test.step("with home, it is stored and accepted", async () => {
          await expectConnected(tab);
          await setUpHome(tab, server);
          await signIn(tab, server);
          const made = await ask(
            tab,
            "device_copy.list_create",
            { list_name: "Groceries", list_kind: "checklist", private: false },
            "device_copy.list_saved",
          );
          expect(made.saved).toBe(true);
          await addLine(tab, made.list_id, WITH_HOME);
          await expectStored(tab, WITH_HOME);
          await expectAccepted(tab, made.list_id, [WITH_HOME]);
          return made.list_id;
        });

      await test.step("without home, it waits", async () => {
        await server.stopForNow();
        await expect
          .poll(() => received(tab, "session.connect_failed"), "home is away")
          .not.toHaveLength(0);
        await addLine(tab, listId, WITHOUT_HOME);
        await expectLines(tab, listId, [WITH_HOME, WITHOUT_HOME], 1);
      });
      return listId;
    });

    await inBrowser(browserType, async (context) => {
      const older = await openTab(context);
      await test.step("after a restart of the browser, it still waits", () =>
        expectLines(older, listId, [WITH_HOME, WITHOUT_HOME], 1));

      const newer =
        await test.step("a second tab goes on with the copy", async () => {
          await pauseTab(older);
          const newer = await openTab(context);
          await expectLines(newer, listId, [WITH_HOME, WITHOUT_HOME], 1);
          await addLine(newer, listId, IN_SECOND_TAB);
          await expectLines(
            newer,
            listId,
            [WITH_HOME, WITHOUT_HOME, IN_SECOND_TAB],
            2,
          );
          return newer;
        });

      await test.step("home is back, and nothing waits any more", async () => {
        await server.startAgain();
        // Ends the pause before the next try, which may have grown long.
        await expect
          .poll(async () => {
            await send(newer, "session.retry", {});
            return received(newer, "session.welcome");
          }, "the server's welcome")
          .not.toHaveLength(0);
        await expectAccepted(newer, listId, [
          WITH_HOME,
          WITHOUT_HOME,
          IN_SECOND_TAB,
        ]);
      });
    });

    await test.step("another browser gets the lines from the server", () =>
      inBrowser(
        browserType,
        async (context) => {
          const tab = await openTab(context);
          await expectConnected(tab);
          await signIn(tab, server);
          await expectAccepted(tab, listId, [
            WITH_HOME,
            WITHOUT_HOME,
            IN_SECOND_TAB,
          ]);
        },
        "another-browser",
      ));
  } finally {
    await server.stop();
  }
});

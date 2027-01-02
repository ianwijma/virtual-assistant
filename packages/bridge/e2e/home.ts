// A home for the tests: the first set-up of a real server, and signing in to it.
import { expect, type Page } from "@playwright/test";
import type { TestServer } from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import { nameDevice } from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import type {
  AssistantsListed,
  Envelope,
  SettingValue,
  WaitingDevices,
} from "../src/types/protocol";
import { ask, received } from "./browser";

const EMAIL = "ada@example.org";

/** The longest a set-up takes, with the download of the speech models. */
export const SET_UP_WAIT_MS = 240_000;

interface ServerMessage {
  type: string;
  body: object;
  /** Send it again until the answer has this type: the server is not ready yet. */
  until?: string;
  /** Send it once the approved device has its name: it is a device only then. */
  waitsForName?: boolean;
}

export async function expectConnected(tab: Page) {
  await expect
    .poll(() => received(tab, "session.welcome"), "the server's welcome")
    .not.toHaveLength(0);
}

/**
 * Send these messages to the server on a connection of their own, each after the
 * answer to the one before. Gives the answers. The core of the web app sends
 * nothing but the sign-in until it is signed in, so the first set-up goes this
 * way, as it does from the admin panel. `signin.code` gets the code that
 * `mailedCode` gives. `assistants.change` is of the first assistant of the
 * `assistants.list` right before it, and its body is only what changes.
 * `devices.approve` and `settings.write` are of the first device of the
 * `devices.list_waiting` before them.
 */
async function askServer(
  tab: Page,
  messages: ServerMessage[],
  mailedCode: () => Promise<string>,
  nameApproved: () => Promise<void> = async () => {},
) {
  await tab.exposeFunction("mailedCode", mailedCode);
  await tab.exposeFunction("nameApproved", nameApproved);
  return tab.evaluate(
    async ({ messages, longestWaitMs }) => {
      const { mailedCode, nameApproved } = window as unknown as {
        mailedCode: () => Promise<string>;
        nameApproved: () => Promise<void>;
      };
      const socket = new WebSocket(`wss://${location.host}/connection`);
      const answers: Envelope[] = [];
      let lastId = 0;
      try {
        await new Promise<void>((resolve, reject) => {
          const waitingDevice = () => {
            const listed = answers.find(
              ({ type }) => type === "devices.waiting_list",
            )?.body as WaitingDevices | undefined;
            return listed?.devices[0]?.device;
          };
          const sendNext = async () => {
            const message = messages[answers.length];
            if (!message) return resolve();
            if (message.waitsForName) await nameApproved();
            const { type } = message;
            let body = message.body;
            if (type === "signin.code") {
              body = { ...body, code: await mailedCode() };
            }
            if (type === "assistants.change") {
              const listed = answers.at(-1)?.body as AssistantsListed;
              const { assistant, ...record } = listed.assistants[0];
              body = { assistant, draft: { ...record, ...body } };
            }
            if (type === "devices.approve") {
              body = { device: waitingDevice() };
            }
            if (type === "settings.write") {
              body = {
                owner: { type: "device", device: waitingDevice() },
                ...body,
              };
            }
            socket.send(JSON.stringify({ type, id: ++lastId, body }));
          };
          socket.onopen = sendNext;
          socket.onmessage = ({ data }) => {
            if (typeof data !== "string") return;
            const answer: Envelope = JSON.parse(data);
            if (answer.re !== lastId) return;
            const { until } = messages[answers.length] ?? {};
            if (until && answer.type !== until) {
              setTimeout(sendNext, 2000);
              return;
            }
            answers.push(answer);
            sendNext();
          };
          const failWith = (what: string) => {
            const types = answers.map(({ type }) => type).join(", ");
            reject(new Error(`the server ${what} after: ${types}`));
          };
          socket.onclose = () => failWith("hung up");
          setTimeout(() => failWith("did not go on"), longestWaitMs);
        });
      } finally {
        socket.close();
      }
      return answers;
    },
    { messages, longestWaitMs: SET_UP_WAIT_MS },
  );
}

const hello: ServerMessage = {
  type: "session.hello",
  body: {
    version: { major: 1, minor: 0 },
    app_version: "test",
    capabilities: { screen: true, text_input: true },
  },
};

/**
 * The admin approves the one device that waits, which is this page, on a
 * connection of their own. The page then gets this name, and from the admin these
 * settings.
 */
export async function approveWaitingDevice(
  tab: Page,
  server: TestServer,
  deviceName: string,
  settings: SettingValue[],
) {
  const mailsBefore = server.mail.countTo(EMAIL);
  const answers = await askServer(
    tab,
    [
      hello,
      { type: "signin.email", body: { email: EMAIL } },
      { type: "signin.code", body: { email: EMAIL } },
      {
        type: "signin.register",
        body: {
          kind: "personal",
          form: "admin_panel",
          name: "Panel",
          capabilities: { screen: true },
        },
      },
      { type: "devices.list_waiting", body: {} },
      { type: "devices.approve", body: {} },
      {
        type: "settings.write",
        body: { values: settings },
        waitsForName: true,
      },
    ],
    () => server.mail.codeTo(EMAIL, mailsBefore),
    () => nameDevice(tab, deviceName, "Kitchen"),
  );
  expect(answers.slice(-2)).toMatchObject([
    { type: "devices.done" },
    { type: "settings.written", body: { denied: [] } },
  ]);
}

/**
 * The whole first set-up: the server signs in no web app before that. `more` is
 * sent after it, as the first admin. Gives the answers to that.
 */
export async function setUpHome(
  tab: Page,
  server: TestServer,
  more: ServerMessage[] = [],
  /** It is called with "Hey" and this name. */
  assistantName = "Heem",
) {
  const address = "casa.invalid";
  const setUp: ServerMessage[] = [
    hello,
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
        assistant_name: assistantName,
        language: "en",
        provider_name: "openrouter",
        model_name: "stub",
        api_key: "sk-test-key",
        household_address: address,
      },
    },
  ];
  const answers = await askServer(tab, [...setUp, ...more], () =>
    server.mail.codeTo(EMAIL, 0),
  );
  expect(answers.slice(0, setUp.length).map(({ type }) => type)).toEqual([
    "session.welcome",
    "setup.saved",
    "setup.saved",
    "signin.code_sent",
    "signin.accepted",
    "setup.saved",
  ]);
  return answers.slice(setUp.length);
}

/** Sign this browser in as a web app of the person, with a mailed code. */
export async function signIn(tab: Page, server: TestServer) {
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

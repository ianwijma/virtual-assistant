// The web app that a server package holds, served by that package, which runs as
// an installed server does: chat by typing, the page kept in the browser, and
// home off and on again, in both forms. Only the language model is a stand-in.
import { existsSync } from "node:fs";
import { get } from "node:https";
import { join } from "node:path";
import { type BrowserContext, expect, type Page } from "@playwright/test";
import { ADMIN } from "../../../../apps/web-admin/src/pages/member/e2e/panelSteps";
import {
  startTestServer,
  type TestServer,
} from "../../../../apps/web-admin/src/pages/member/e2e/testServer";
import {
  area,
  askToJoin,
  nameDevice,
  setUpAsPersonal,
  tryAgain,
  webAppAddress,
} from "../../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { test } from "../browser";
import { inWebAppBrowser, isKept } from "../kept-page";
import { Connection } from "../measure/connection";
import {
  approveDevice,
  setUpFirstAdmin,
  startLanguageModel,
} from "../measure/talking-home";
import { SERVER_PORT } from "../page-address";
import { HOUSEHOLD_HOST, TURN_WAIT_MS } from "../talking";
import {
  addLine,
  awayBar,
  expectNothingWaits,
  idleScreen,
  makeList,
  openApp,
  RECONNECT_WAIT_MS,
  waitingMark,
} from "../without-home-steps";

const ASSISTANT = "Heem";
const FIRST_ANSWER = "It is five minutes past noon in the kitchen.";
const LATER_ANSWER = "Home is back, and it still answers.";
const KITCHEN_TABLET = "Kitchen tablet";

function packageFolder() {
  const folder = process.env.HEEM_PACKAGE_DIR;
  if (!folder || !existsSync(join(folder, "heem-server"))) {
    throw new Error(
      `HEEM_PACKAGE_DIR must name the folder of an unpacked server package, with heem-server in it. It is "${folder ?? ""}". \`just e2e-package <tarball>\` sets it.`,
    );
  }
  return folder;
}

/** A connection as the measurements make one, here from Node. */
async function connect(port: number) {
  // Node's WebSocket takes no certificate of its own, as Bun's does. Only the
  // server of this test is reached while it opens.
  const before = process.env.NODE_TLS_REJECT_UNAUTHORIZED;
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
  try {
    return await Connection.open(port);
  } finally {
    if (before === undefined) delete process.env.NODE_TLS_REJECT_UNAUTHORIZED;
    else process.env.NODE_TLS_REJECT_UNAUTHORIZED = before;
  }
}

/**
 * The version that the server says, from the file that a page asks it for. A
 * release dry run gives another one than Cargo.toml has here.
 */
const servedVersion = (server: TestServer) =>
  new Promise<string>((resolve, reject) => {
    const address = `${server.origin}/app/version.json`;
    get(address, { rejectUnauthorized: false }, (response) => {
      let body = "";
      response.setEncoding("utf8");
      response.on("data", (part) => {
        body += part;
      });
      response.on("end", () => {
        try {
          resolve(JSON.parse(body).server_version);
        } catch {
          reject(new Error(`${address} gave ${response.statusCode}: ${body}`));
        }
      });
    }).on("error", reject);
  });

interface PackagedHome {
  server: TestServer;
  /** Of the web app, at the household's address. */
  address: string;
  /** Of the server, and so of the page that it serves. */
  version: string;
  /** The first admin's own connection, until the server stops. */
  admin: Connection;
  /** What the language model answers from now on. */
  answerWith(answer: string): void;
}

/** Work with the package's server, its first set-up finished. */
async function withPackagedHome(work: (home: PackagedHome) => Promise<void>) {
  const packageDir = packageFolder();
  let answer = FIRST_ANSWER;
  const stopModel = await startLanguageModel(() => answer);
  try {
    const server = await startTestServer({
      packageDir,
      httpsPort: SERVER_PORT,
    });
    try {
      const admin = await connect(SERVER_PORT);
      try {
        await setUpFirstAdmin(admin, server.mail, ADMIN, ASSISTANT);
        await work({
          server,
          address: webAppAddress(server).replace(
            "heem.invalid",
            HOUSEHOLD_HOST,
          ),
          version: await servedVersion(server),
          admin,
          answerWith: (next) => {
            answer = next;
          },
        });
      } finally {
        admin.close();
      }
    } finally {
      await server.stop();
    }
  } finally {
    stopModel();
  }
}

/** Types to the assistant in Chat, and gets the language model's answer. */
const chat = (tab: Page, words: string, answer: string) =>
  test.step(`chat by typing: ${words}`, async () => {
    // The first is the area: the assistant's screen has a button of this name too.
    await area(tab, "Chat").first().click();
    const field = tab.getByRole("textbox", { name: `Message ${ASSISTANT}` });
    await field.fill(words);
    await field.press("Enter");
    await expect(
      tab.getByText(answer).filter({ visible: true }).first(),
    ).toBeVisible({ timeout: TURN_WAIT_MS });
  });

/** The server is back: the page reaches it again. */
const expectHomeBack = (tab: Page) =>
  expect(tryAgain(tab)).toHaveCount(0, { timeout: RECONNECT_WAIT_MS });

test("a person's own browser chats on the packaged web app, which then opens without home and sends what waits", async ({
  browserType,
}) => {
  await withPackagedHome(async ({ server, address, version, answerWith }) => {
    /** The same browser each time. It is closed after the work. */
    const inBrowserOfPerson = (
      work: (context: BrowserContext) => Promise<void>,
    ) => inWebAppBrowser(browserType, work, "personal");

    await inBrowserOfPerson(async (context) => {
      const tab = await openApp(context, address);
      await setUpAsPersonal(tab, server, "Laptop");
      await makeList(tab);
      await chat(tab, "What time is it?", FIRST_ANSWER);
      await isKept(tab, version);
    });
    await server.stopForNow();

    await inBrowserOfPerson(async (context) => {
      const tab = await openApp(context, address);
      await test.step("it opens without home, and says so", async () => {
        await expect(area(tab, "Overview")).toBeVisible();
        await expect(awayBar(tab)).toBeVisible();
      });
      await test.step("a line that is added waits", async () => {
        await addLine(tab, "Tea");
        await expect(waitingMark(tab).first()).toBeVisible();
      });
      await test.step("it is sent once home is back", async () => {
        await server.startAgain();
        await expectHomeBack(tab);
        await expect(waitingMark(tab)).toHaveCount(0);
        await expectNothingWaits(tab);
      });
      answerWith(LATER_ANSWER);
      await chat(tab, "And now?", LATER_ANSWER);
    });
  });
});

test("a household browser chats on the packaged web app, which then opens without home on its idle screen", async ({
  browserType,
}) => {
  await withPackagedHome(
    async ({ server, address, version, admin, answerWith }) => {
      /** The same browser each time. It is closed after the work. */
      const inKitchen = (work: (context: BrowserContext) => Promise<void>) =>
        inWebAppBrowser(browserType, work, "kitchen");

      await inKitchen(async (context) => {
        const tab = await openApp(context, address);
        await askToJoin(tab);
        await test.step("the admin approves it", async () => {
          const device = await approveDevice(admin);
          await nameDevice(tab, KITCHEN_TABLET, "Kitchen");
          // At night the idle screen is dark, without a light sensor by the hours.
          await admin.ask(
            "settings.write",
            {
              owner: { type: "device", device },
              values: [{ setting_key: "light_and_dark", value: "light" }],
            },
            "settings.written",
          );
          await expect(idleScreen(tab)).toBeVisible();
        });
        await idleScreen(tab).click();
        await chat(tab, "What time is it?", FIRST_ANSWER);
        await isKept(tab, version);
      });
      await server.stopForNow();

      await inKitchen(async (context) => {
        const tab = await openApp(context, address);
        await test.step("it opens on its idle screen without home", async () => {
          await expect(idleScreen(tab)).toBeVisible();
          await expect(awayBar(tab)).toBeVisible();
        });
        await server.startAgain();
        await expectHomeBack(tab);
        answerWith(LATER_ANSWER);
        await idleScreen(tab).click();
        await chat(tab, "And now?", LATER_ANSWER);
      });
    },
  );
});

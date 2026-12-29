import { connect, createServer, type Socket } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { ADMIN, next } from "../../pages/member/e2e/panelSteps";
import {
  startTestServer,
  type TestServer,
} from "../../pages/member/e2e/testServer";

/** A way to the server that can drop every connection, as a phone does. */
async function startWay(server: TestServer) {
  const serverPort = Number(new URL(server.origin).port);
  const sockets = new Set<Socket>();
  const way = createServer((near) => {
    const far = connect(serverPort, "127.0.0.1");
    for (const [socket, other] of [
      [near, far],
      [far, near],
    ] as const) {
      sockets.add(socket);
      socket.on("error", () => {});
      socket.on("close", () => {
        sockets.delete(socket);
        other.destroy();
      });
      socket.pipe(other);
    }
  });
  await new Promise<void>((resolve) =>
    way.listen(0, "127.0.0.1", () => resolve()),
  );
  const address = way.address();
  if (address === null || typeof address === "string") {
    throw new Error("the way to the server has no port");
  }
  const cut = () => {
    for (const socket of sockets) socket.destroy();
  };
  return {
    origin: `https://localhost:${address.port}`,
    cut,
    stop() {
      cut();
      way.close();
    },
  };
}

let server: TestServer;
let way: Awaited<ReturnType<typeof startWay>>;

test.beforeAll(async () => {
  server = await startTestServer();
  way = await startWay(server);
});
test.afterAll(async () => {
  way?.stop();
  await server?.stop();
});

test.use({ viewport: { width: 390, height: 844 } });

/** Marks the page, to tell later whether it was loaded again. */
const mark = (page: Page) =>
  page.evaluate(() => Object.assign(window, { sameLoad: true }));
const isSameLoad = (page: Page) =>
  page.evaluate(() => (window as { sameLoad?: boolean }).sameLoad === true);

/** The phone drops the connection, and the page is seen again. */
async function awayAndBack(page: Page) {
  way.cut();
  await page.evaluate(() =>
    document.dispatchEvent(new Event("visibilitychange")),
  );
}

test("going away and coming back costs nothing that was typed in the set-up", async ({
  page,
}) => {
  await page.goto(way.origin);
  await page.getByRole("button", { name: "Get started" }).click();
  await page.getByLabel("Host").fill("127.0.0.1");
  await page.getByLabel("Port").fill(String(server.mail.port));
  await page.getByRole("combobox", { name: "Security" }).click();
  await page.getByRole("option", { name: "No encryption" }).click();
  await page.getByLabel("From address").fill("heem@example.org");

  // The mail step, before any sign-in: the same page, connected again.
  await mark(page);
  await awayAndBack(page);
  await expect(page.getByLabel("Host")).toHaveValue("127.0.0.1");
  // The browser loads the page again: what was typed is still there.
  await page.reload();
  await expect(page.getByLabel("Host")).toHaveValue("127.0.0.1");
  await expect(page.getByLabel("Port")).toHaveValue(String(server.mail.port));
  await expect(page.getByLabel("From address")).toHaveValue("heem@example.org");
  await mark(page);
  await awayAndBack(page);
  await next(page);

  // The code is read in another app: it still works afterwards.
  await page.getByLabel("Email").fill(ADMIN);
  await next(page);
  await page.getByText(`Enter the code sent to ${ADMIN}`).waitFor();
  const code = await server.mail.codeTo(ADMIN, 0);
  await awayAndBack(page);
  await page.locator("input").first().focus();
  await page.keyboard.type(code);
  await next(page);
  await expect(
    page.getByRole("heading", { name: "Your household" }),
  ).toBeVisible();

  // The household step, signed in.
  await page.getByLabel("Name").fill("Lovelace");
  await page.getByLabel("Address").fill("heem.invalid");
  await awayAndBack(page);
  await expect(page.getByLabel("Name")).toHaveValue("Lovelace");
  await expect(page.getByLabel("Address")).toHaveValue("heem.invalid");
  await next(page);
  await page.getByRole("button", { name: "Continue anyway" }).click();
  await expect(page.getByLabel("API key", { exact: true })).toBeVisible();
  expect(await isSameLoad(page)).toBe(true);
});

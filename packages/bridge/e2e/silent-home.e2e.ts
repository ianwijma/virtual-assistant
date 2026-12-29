// Home goes away without closing the connection, as when its power fails. The
// browser says nothing of that for minutes: the core's own ping finds it out.
import { expect } from "@playwright/test";
import { startTestServer } from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import { inBrowser, openTab, received, test } from "./browser";
import { SERVER_PORT } from "./page-address";

/** A ping goes out every 15 seconds, and its answer may take 30. */
const LOST_WITHIN_MS = 45_000;
const SOME_TIME_MS = 5_000;

test("a home that falls silent is noticed, and one that answers is kept", async ({
  browserType,
}) => {
  // The pings are the core's own, the same in every browser.
  test.skip(browserType.name() !== "chromium", "one browser is enough");
  test.setTimeout(180_000);
  const server = await startTestServer({ httpsPort: SERVER_PORT });
  try {
    await inBrowser(browserType, async (context) => {
      const tab = await openTab(context);
      const lost = () => received(tab, "session.connect_failed");
      await expect
        .poll(() => received(tab, "session.welcome"), "the server's welcome")
        .not.toHaveLength(0);
      const lostBefore = (await lost()).length;

      await tab.waitForTimeout(LOST_WITHIN_MS + SOME_TIME_MS);
      expect(await lost(), "home answers the pings").toHaveLength(lostBefore);
      expect(
        await received(tab, "health.pong"),
        "the page asked for no answer",
      ).toHaveLength(0);

      server.freeze();
      await expect
        .poll(async () => (await lost()).length, {
          message: "the page hears that home is away",
          timeout: LOST_WITHIN_MS + SOME_TIME_MS,
        })
        .toBeGreaterThan(lostBefore);
    });
  } finally {
    await server.stop();
  }
});

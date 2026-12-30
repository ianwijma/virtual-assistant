// Home took a step back to an older version while the browser kept the web app's
// newer page: nothing is sent to it, and a change waits for a newer server.
import { expect, type Page } from "@playwright/test";
import { startTestServer } from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import { ask, inBrowser, openTab, received, test } from "./browser";
import { expectConnected, setUpHome, signIn } from "./home";
import { SERVER_PORT } from "./page-address";

const OLDER_VERSION = { HEEM_TEST_VERSION: "0.0.0" };

/** The kinds of the changes that wait to be sent. */
async function waitingChanges(tab: Page) {
  const state = await ask(
    tab,
    "device_copy.sync_state_read",
    {},
    "device_copy.sync_state",
  );
  return state.waiting_changes.map((change) => change.event_kind);
}

const socketAddresses = (tab: Page) =>
  tab.evaluate(() => window.savedCopy.socketAddresses);

test("nothing is sent to an older server, and a change waits for a newer one", async ({
  browserType,
}) => {
  test.setTimeout(240_000);
  const server = await startTestServer({ httpsPort: SERVER_PORT });
  try {
    await inBrowser(browserType, async (context) => {
      const first = await openTab(context);
      await expectConnected(first);
      await setUpHome(first, server);
      await signIn(first, server);
      const made = await ask(
        first,
        "device_copy.list_create",
        { list_name: "Groceries", list_kind: "checklist", private: false },
        "device_copy.list_saved",
      );
      await expect.poll(() => waitingChanges(first)).toEqual([]);

      await server.stopForNow();
      await ask(
        first,
        "device_copy.list_item_add",
        { list_id: made.list_id, item_text: "tea" },
        "device_copy.list_saved",
      );
      await server.startAgain({ env: OLDER_VERSION });

      // A page that opens with the kept sign-in, and tries again by itself.
      const tab = await openTab(context);
      const olderFailures = async () => {
        const failures = await received(tab, "session.connect_failed");
        return failures.filter(
          (body) => (body as { failure?: string }).failure === "older_server",
        ).length;
      };
      await expect.poll(olderFailures).toBeGreaterThanOrEqual(3);
      expect(await socketAddresses(tab)).toEqual([]);
      expect(await received(tab, "session.welcome")).toEqual([]);
      expect(await waitingChanges(tab)).toEqual(["list.item_added"]);

      await server.stopForNow();
      await server.startAgain();
      // The pause before the next try may have grown to 30 seconds.
      await expect
        .poll(() => waitingChanges(tab), { timeout: 60_000 })
        .toEqual([]);
      // What the list of none above rests on: an opened one is seen.
      expect(await socketAddresses(tab)).not.toEqual([]);
    });
  } finally {
    await server.stop();
  }
});

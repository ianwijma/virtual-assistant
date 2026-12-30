// The steps of the built web app around home being off, which the tests on a
// server from the build and on a packaged one share.
import { type BrowserContext, expect, type Page } from "@playwright/test";
import {
  area,
  heading,
} from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { receivedOf, tellCore, trace } from "./waking";

/** The pause before the core's next try may have grown to 30 seconds. */
export const RECONNECT_WAIT_MS = 60_000;

/** The list that `makeList` makes. */
export const LIST = "Groceries";

export async function openApp(context: BrowserContext, address: string) {
  const tab = await context.newPage();
  await trace(tab);
  await tab.goto(address);
  return tab;
}

export const idleScreen = (tab: Page) =>
  tab.getByRole("button", { name: "Show the areas" });

export const waitingMark = (tab: Page) =>
  tab.getByText("Waiting to send", { exact: true });

export const awayBar = (tab: Page) =>
  tab.getByText(/^Home cannot be reached\. Showing the copy from \d\d:\d\d\.$/);

/** What waits to be sent, as kinds of events. */
export async function waitingChanges(tab: Page) {
  const answers = () => receivedOf(tab, "device_copy.sync_state");
  const before = (await answers()).length;
  await tellCore(tab, "device_copy.sync_state_read", {});
  await expect
    .poll(async () => (await answers()).length)
    .toBeGreaterThan(before);
  return (await answers())
    .at(-1)
    ?.waiting_changes.map(({ event_kind }) => event_kind);
}

export const expectNothingWaits = (tab: Page) =>
  expect
    .poll(() => waitingChanges(tab), { timeout: RECONNECT_WAIT_MS })
    .toEqual([]);

export async function makeList(tab: Page) {
  await area(tab, "Lists").click();
  await tab.getByRole("button", { name: "New list" }).click();
  const sheet = tab.getByRole("dialog", { name: "New list" });
  await sheet.getByLabel("Name").fill(LIST);
  await sheet.getByRole("button", { name: "Create" }).click();
  await expect(sheet).toHaveCount(0);
  await expectNothingWaits(tab);
}

export async function openList(tab: Page) {
  await area(tab, "Lists").click();
  await tab
    .getByRole("button", { name: new RegExp(`^${LIST}`) })
    .first()
    .click();
  await expect(heading(tab, LIST)).toBeVisible();
}

/** On the page of the list, by touching it. */
export async function addLine(tab: Page, line: string) {
  await openList(tab);
  await tab.getByRole("button", { name: "Add an item", exact: true }).click();
  const field = tab.getByRole("textbox", { name: "Add an item" });
  await field.fill(line);
  await field.press("Enter");
  await expect(
    tab.getByRole("button", { name: line, exact: true }),
  ).toBeVisible();
}

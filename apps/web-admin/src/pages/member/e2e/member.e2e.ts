import type { Messages } from "@heem/bridge";
import { expect, type Page, test } from "@playwright/test";
import { ADMIN, ask, setUp, signIn } from "./panelSteps";
import { startTestServer } from "./testServer";

const MEMBER = "grace@example.org";

/** The names of the buttons the page shows, in order. */
const buttons = async (page: Page) =>
  (await page.getByRole("button").allInnerTexts()).filter((name) => name);

test("a member signs in to the admin panel on a real server", async ({
  browser,
}) => {
  const server = await startTestServer();
  const open = async () => {
    const page = await (await browser.newContext()).newPage();
    await page.goto(server.origin);
    return page;
  };
  try {
    const admin = await open();
    await setUp(admin, server);
    const invited = await ask(admin, "people.invite", {
      email: MEMBER,
      role: "member",
    });
    expect(invited.type).toBe("people.invited");
    const { person } = invited.body as Messages["people.invited"];

    // The member is not refused: they land on their own profile.
    const member = await open();
    await signIn(member, server, MEMBER);
    await expect(
      member.getByRole("heading", { name: "grace", exact: true }),
    ).toBeVisible();
    await expect(member.getByText(MEMBER)).toBeVisible();
    await expect(member.getByText("Member", { exact: true })).toBeVisible();
    await expect
      .poll(() => buttons(member))
      .toEqual(["Profile", "Settings", "Sign out"]);

    // A changed setting is stored by the server.
    await member.getByRole("button", { name: "Settings" }).click();
    const history = member.getByRole("switch", { name: "Advanced history" });
    await expect(history).not.toBeChecked();
    await history.click();
    const save = member.getByRole("button", { name: "Save" });
    await save.click();
    await expect(save).toBeHidden();
    const stored = await ask(admin, "settings.read", {
      owner: { type: "person", person },
      setting_keys: ["chat_history_advanced_mode"],
    });
    expect((stored.body as Messages["settings.values"]).values).toEqual([
      { setting_key: "chat_history_advanced_mode", value: true },
    ]);

    // An admin who signs in still gets the admin's panel.
    const adminAgain = await open();
    await signIn(adminAgain, server, ADMIN);
    await expect(
      adminAgain.getByRole("heading", { name: "People" }),
    ).toBeVisible();
    await expect
      .poll(() => buttons(adminAgain))
      .toEqual(expect.arrayContaining(["People", "AI providers", "Speech"]));
  } finally {
    await server.stop();
  }
});

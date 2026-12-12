/// <reference types="node" />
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
  // With MEMBER_SHOTS_DIR set, the member's pages are saved as pictures.
  const shot = async (page: Page, name: string) => {
    const dir = process.env.MEMBER_SHOTS_DIR;
    if (!dir) return;
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.screenshot({ path: `${dir}/${name}.png` });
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
      .toEqual([
        "Profile",
        "Assistants",
        "Devices",
        "Notifications",
        "Settings",
        "Sign out",
      ]);
    await shot(member, "profile");

    // The admin has the household assistant (from set-up) and a personal one.
    const people = await ask(admin, "people.list", {});
    const adminPerson = (people.body as Messages["people.listed"]).people.find(
      (one) => one.email === ADMIN,
    )?.person;
    expect(adminPerson).toBeTruthy();
    const household = await ask(admin, "assistants.list", {});
    const householdId = (household.body as Messages["assistants.listed"])
      .assistants[0]?.assistant;
    expect(householdId).toBeTruthy();
    const adminOwn = await ask(admin, "assistants.create", {
      draft: {
        name: "Ada's own",
        language: "en",
        serves_guests: false,
        owner: { type: "person", person: adminPerson as string },
        shared_with_household: false,
        provider_name: "",
        model_name: "test-model",
        modules: { type: "all" },
        wake_phrases: [],
        devices: { type: "all" },
      },
    });
    expect(adminOwn.type).toBe("assistants.created");

    // The member's Assistants list holds neither of them. They make two own
    // assistants through the page and remove one.
    await member.getByRole("button", { name: "Assistants" }).click();
    await expect(
      member.getByRole("button", { name: "Add an assistant" }),
    ).toBeVisible();
    await expect(member.getByText("Ada's own")).toHaveCount(0);
    await expect(member.getByText("Household", { exact: true })).toHaveCount(0);
    for (const name of ["Grace one", "Grace two"]) {
      await member.getByRole("button", { name: "Add an assistant" }).click();
      await member.getByLabel("Name", { exact: true }).fill(name);
      await member.getByRole("button", { name: "Save" }).click();
      await expect(member.getByRole("button", { name })).toBeVisible();
    }
    await member.getByRole("button", { name: "Grace two" }).click();
    await member.getByRole("button", { name: "Remove assistant" }).click();
    await member.getByPlaceholder("Type it here").fill("Remove");
    await member
      .getByRole("group", { name: "Remove assistant" })
      .getByRole("button", { name: "Remove assistant" })
      .click();
    await expect(member.getByRole("button", { name: "Grace two" })).toHaveCount(
      0,
    );
    await member.getByRole("button", { name: "Grace one" }).click();
    await expect(
      member.getByRole("button", { name: "Grace one" }),
    ).toBeVisible();
    await shot(member, "assistants");
    const own = await ask(member, "assistants.list", {});
    expect(
      (own.body as Messages["assistants.listed"]).assistants.map(
        (one) => one.name,
      ),
    ).toEqual(["Grace one"]);

    // The Devices list holds the member's own device, not the admin's.
    const adminDevices = await ask(admin, "devices.list", {});
    const adminDevice = (adminDevices.body as Messages["devices.listed"])
      .devices[0];
    expect(adminDevice).toBeTruthy();
    const memberDevices = await ask(member, "devices.list", {});
    const memberList = (memberDevices.body as Messages["devices.listed"])
      .devices;
    expect(memberList).toHaveLength(1);
    expect(memberList[0]?.device).not.toBe(adminDevice?.device);
    await member.getByRole("button", { name: "Devices" }).click();
    await expect(member.getByText("All devices")).toBeVisible();
    await expect(member.getByText("Waiting for approval")).toHaveCount(0);
    await expect(
      member.getByRole("button", { name: "Invite a household device" }),
    ).toHaveCount(0);
    await shot(member, "devices");

    // The Notifications page is reachable.
    await member.getByRole("button", { name: "Notifications" }).click();
    await member.waitForLoadState("networkidle");
    await shot(member, "features");

    // The server refuses what is not the member's.
    const refused = [
      await ask(member, "assistants.get", { assistant: householdId as string }),
      await ask(member, "devices.rename", {
        device: adminDevice?.device as string,
        name: "taken over",
      }),
      await ask(member, "people.get", { person: adminPerson as string }),
      await ask(member, "ai_providers.list", {}),
      await ask(member, "feedback.list", {}),
    ];
    for (const answer of refused) {
      expect(answer.type).not.toBe("assistants.found");
      expect(answer.type).not.toBe("devices.renamed");
      expect(answer.type).not.toBe("people.found");
      expect(answer.type).not.toBe("providers.listed");
      expect(answer.type).not.toBe("reports.listed");
    }

    // Go back to Settings for the stored-setting check.
    await member.getByRole("button", { name: "Settings" }).click();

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

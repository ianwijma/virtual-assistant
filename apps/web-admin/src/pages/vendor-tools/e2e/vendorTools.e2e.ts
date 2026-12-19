import type { Messages } from "@heem/bridge";
import { expect, test } from "@playwright/test";
import { ask, setUp } from "../../member/e2e/panelSteps";
import { startTestServer } from "../../member/e2e/testServer";

// Nothing is downloaded: the test only reads the tools' state.
test("the AI tools page lists both tools as not installed", async ({
  browser,
}) => {
  const server = await startTestServer();
  try {
    const page = await (await browser.newContext()).newPage();
    await page.goto(server.origin);
    await setUp(page, server);

    const listed = await ask(page, "vendor_tools.list", {});
    expect(listed.type).toBe("vendor_tools.states");
    const { tools } = listed.body as Messages["vendor_tools.states"];
    expect(
      tools.map((tool) => [tool.tool_name, tool.install.type]).sort(),
    ).toEqual([
      ["claude_code", "not_installed"],
      ["codex", "not_installed"],
    ]);

    // The side-bar entry opens the page: two cards, each with Install.
    await page.getByRole("button", { name: "AI tools", exact: true }).click();
    await expect(page.getByRole("heading", { name: "AI tools" })).toBeVisible();
    await expect(page.getByText("Not installed")).toHaveCount(2);
    await expect(page.getByRole("button", { name: "Install" })).toHaveCount(2);
  } finally {
    await server.stop();
  }
});

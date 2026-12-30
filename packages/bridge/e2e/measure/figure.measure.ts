// How long the built web app works on each frame of the figure, in a Chromium whose
// processor is slowed down. A rough number: see docs/reference/listening-pages.md.
// figure-table.ts makes the table.
import { expect, test } from "@playwright/test";
import { MEASURED, SLOWED_DOWN } from "./figure-table";

/** 1 is the runner as it is, to compare the others with. */
for (const times of [1, 4, 6]) {
  test(`the figure, the processor slowed down ${times} times`, {
    annotation: { type: SLOWED_DOWN, description: String(times) },
  }, async ({ page }) => {
    const browser = await page.context().newCDPSession(page);
    await browser.send("Emulation.setCPUThrottlingRate", { rate: times });
    await page.goto("/app/measure-figure.html");
    const result = page.locator("[data-figure-measurement]");
    const failure = page.locator("[data-figure-failure]");
    await expect(result.or(failure)).toBeVisible({ timeout: 200_000 });
    if (await failure.isVisible()) {
      throw new Error((await failure.textContent()) ?? "");
    }
    test.info().annotations.push({
      type: MEASURED,
      description:
        (await result.getAttribute("data-figure-measurement")) ?? undefined,
    });
  });
}

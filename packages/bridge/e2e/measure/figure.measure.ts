// How long the built web app works on each frame of the figure, in a Chromium whose
// processor is slowed down. A rough number: see docs/reference/listening-pages.md.
import { appendFileSync } from "node:fs";
import { cpus } from "node:os";
import { expect, test } from "@playwright/test";

/** 1 is the runner as it is, to compare the others with. */
const SLOWED_DOWN = [1, 4, 6];
/** From docs/design/technical/figure/rendering.md, "The budget". */
const FRAME_BUDGET_MS = 8;
const MOST_FRAMES_PER_SECOND = 30;

/** As the page gives it: `FrameTimes` in apps/web-voice/src/measure. */
interface FrameTimes {
  framesPerSecond: number;
  meanFrameMs: number;
  slowFrameMs: number;
}

const lines: string[] = [];
let drawnBy = "nothing: no measurement was finished";

for (const times of SLOWED_DOWN) {
  test(`the figure, the processor slowed down ${times} times`, async ({
    page,
  }) => {
    const browser = await page.context().newCDPSession(page);
    await browser.send("Emulation.setCPUThrottlingRate", { rate: times });
    await page.goto("/app/?measure=figure");
    const result = page.locator("[data-figure-measurement]");
    const failure = page.locator("[data-figure-failure]");
    await expect(result.or(failure)).toBeVisible({ timeout: 200_000 });
    if (await failure.isVisible()) {
      throw new Error((await failure.textContent()) ?? "");
    }

    const measured = JSON.parse(
      (await result.getAttribute("data-figure-measurement")) ?? "",
    ) as { atRest: FrameTimes; speaking: FrameTimes; graphics: string };
    drawnBy = measured.graphics;
    for (const [what, one] of [
      ["at rest", measured.atRest],
      ["speaking", measured.speaking],
    ] as const) {
      const cells = [
        `${times} times`,
        what,
        one.framesPerSecond.toFixed(1),
        `${one.meanFrameMs.toFixed(1)} ms`,
        `${one.slowFrameMs.toFixed(1)} ms`,
        one.slowFrameMs <= FRAME_BUDGET_MS ? "yes" : "no",
      ];
      lines.push(`| ${cells.join(" | ")} |`);
    }
  });
}

test.afterAll(() => {
  const text = `## The figure in a slowed-down browser: a ROUGH number

- **Rough:** this machine has no graphics card, so Chromium draws in software, and only the page's own thread is slowed down. It is not a tablet. A real one is measured with the page itself, at \`/app/?measure=figure\`.
- Processor of this machine: ${cpus()[0]?.model ?? "unknown"}, ${cpus().length} cores.
- Drawn by: ${drawnBy}.
- The budget: at most ${MOST_FRAMES_PER_SECOND} frames a second, and ${FRAME_BUDGET_MS} ms a frame.

| Slowed down | The figure | Frames a second | Page's work a frame, mean | Page's work a frame, 95th percentile | Work within ${FRAME_BUDGET_MS} ms |
|---|---|---|---|---|---|
${lines.join("\n")}
`;
  console.log(text);
  const summary = process.env.GITHUB_STEP_SUMMARY;
  if (summary) appendFileSync(summary, text);
});

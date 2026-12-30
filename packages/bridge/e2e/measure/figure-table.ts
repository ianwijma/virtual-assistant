// The table of figure.measure.ts. A reporter makes it, since it stays when a test
// fails: Playwright then goes on in a new process.
import { appendFileSync } from "node:fs";
import { cpus } from "node:os";
import type { Reporter, TestCase, TestResult } from "@playwright/test/reporter";

/** The notes of a test: how much the processor is slowed down, and the result. */
export const SLOWED_DOWN = "slowed down";
export const MEASURED = "measured";

/** From docs/design/technical/figure/rendering.md, "The budget". */
const FRAME_BUDGET_MS = 8;
const MOST_FRAMES_PER_SECOND = 30;

/** As the page gives it: `FrameTimes` in apps/web-voice/src/measure. */
interface FrameTimes {
  framesDrawnPerSecond: number;
  meanWorkMs: number;
  slowWorkMs: number;
  slowGapMs: number;
  longestGapMs: number;
}

const COLUMNS = [
  "Slowed down",
  "The figure",
  "Frames drawn a second",
  "Page's work a frame, mean",
  "Page's work a frame, 95th percentile",
  `95th percentile at most ${FRAME_BUDGET_MS} ms`,
  "Between two animation frames, 95th percentile",
  "Between two animation frames, longest",
];

const ms = (value: number) => `${value.toFixed(1)} ms`;

export default class FigureTable implements Reporter {
  private readonly lines: string[] = [];
  private drawnBy = "not known: no measurement was finished";

  onTestEnd(test: TestCase, result: TestResult) {
    const note = (type: string) =>
      result.annotations.find((one) => one.type === type)?.description;
    const times = `${note(SLOWED_DOWN) ?? test.title} times`;
    const text = note(MEASURED);
    if (result.status !== "passed" || !text) {
      const why = (result.error?.message ?? result.status)
        .split("\n")[0]
        ?.replaceAll("|", "/");
      const empty = COLUMNS.slice(2).map(() => " |");
      this.lines.push(`| ${times} | not measured: ${why} |${empty.join("")}`);
      return;
    }
    const measured = JSON.parse(text) as {
      atRest: FrameTimes;
      speaking: FrameTimes;
      graphics: string;
    };
    this.drawnBy = measured.graphics;
    for (const [what, one] of [
      ["at rest", measured.atRest],
      ["speaking", measured.speaking],
    ] as const) {
      const cells = [
        times,
        what,
        one.framesDrawnPerSecond.toFixed(1),
        ms(one.meanWorkMs),
        ms(one.slowWorkMs),
        one.slowWorkMs <= FRAME_BUDGET_MS ? "yes" : "no",
        ms(one.slowGapMs),
        ms(one.longestGapMs),
      ];
      this.lines.push(`| ${cells.join(" | ")} |`);
    }
  }

  onEnd() {
    const text = `## The figure in a slowed-down browser: a ROUGH number

- **Rough:** this machine has no graphics card, so Chromium draws in software, and only the page's own thread is slowed down. It is not a tablet. A real one is measured with the page itself, at \`/app/?measure=figure\`.
- Processor of this machine: ${cpus()[0]?.model ?? "unknown"}, ${cpus().length} cores.
- Drawn by: ${this.drawnBy}.
- The budget: at most ${MOST_FRAMES_PER_SECOND} frames a second, and ${FRAME_BUDGET_MS} ms a frame.
- "Frames drawn" is what the page drew, not what a screen showed. The work is that of the page, without what draws the picture after it.
- The time between two animation frames grows when the page or what draws the picture cannot keep up. It does not say which of the two.

| ${COLUMNS.join(" | ")} |
|${COLUMNS.map(() => "---|").join("")}
${this.lines.join("\n")}
`;
    console.log(text);
    const summary = process.env.GITHUB_STEP_SUMMARY;
    if (summary) appendFileSync(summary, text);
  }
}

/// <reference types="node" />
// Pictures of every enrolment screen as the screens demo draws it from sample
// data (packages/screens/demo/enrolment.tsx): the screens that a run does not
// reach (the very quiet recordings, a lost connection, a refused delete, a
// microphone that is not found, "Record again") and a clean set to compare the
// real run against. These are NOT pictures of the real app: the demo has no
// core and no server.
//
//   bun run --filter @heem/screens demo:dev           (serves on port 5201)
//   cd apps/web-admin && bun ../../scripts/voice-enrolment-proof/demo-shots.ts \
//       http://localhost:5201 <evidence folder>
//
// Playwright comes from apps/web-admin (its Chromium: `bun run --filter
// @heem/web-admin e2e:browser`). Pictures go to
// <evidence folder>/pictures/demo/<screen>-<name>-<app>.png, light scheme.
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "../../apps/web-admin/node_modules/@playwright/test";

const base = process.argv[2] ?? "http://localhost:5201";
const evidence = process.argv[3];
if (!evidence) throw new Error("usage: demo-shots.ts <base url> <evidence>");
const out = join(evidence, "pictures", "demo");
mkdirSync(out, { recursive: true });

// The screen ids of the demo, with the name the picture gets.
const screens: [string, string][] = [
  ["1", "start"],
  ["2", "setup-step"],
  ["3", "card"],
  ["3b", "new-wake-word-card"],
  ["4", "microphone-not-allowed"],
  ["4b", "microphone-not-found"],
  ["5", "sentence"],
  ["6", "wake-word"],
  ["7", "second-assistant"],
  ["8", "paused"],
  ["9", "stop-sheet"],
  ["10", "very-quiet"],
  ["11", "sending"],
  ["12", "done"],
  ["13a", "not-saved-lost"],
  ["13b", "not-saved-refused"],
  ["14", "recorded"],
  ["14b", "delete-refused"],
  ["15", "new-wake-word"],
  ["16", "record-again"],
  ["17", "delete-sheet"],
  ["18", "deleted"],
];

const browser = await chromium.launch();
let count = 0;
for (const app of ["phone", "desktop"]) {
  const page = await browser.newPage({
    viewport: { width: 1100, height: 900 },
  });
  for (const [id, name] of screens) {
    await page.goto(
      `${base}/enrolment.html?screen=${id}&app=${app}&scheme=light`,
    );
    const frame = page.getByTestId("frame").first();
    try {
      await frame.waitFor({ timeout: 5000 });
    } catch {
      console.log(`no frame: ${id} ${app}`);
      continue;
    }
    await page.waitForTimeout(300);
    await frame.screenshot({
      path: join(out, `${id.padStart(2, "0")}-${name}-${app}.png`),
    });
    count++;
  }
  await page.close();
}
await browser.close();
console.log(`${count} pictures in ${out}`);

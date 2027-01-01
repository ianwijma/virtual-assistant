// Screenshots every panel, then the four boards. Needs the vite server on 5297.
import { chromium } from "../../../apps/web-admin/node_modules/@playwright/test/index.mjs";

const out = "/tmp/heem-device-setup";
const url = "http://localhost:5297/";
const browser = await chromium.launch({
  // The browser that is installed; this package asks for an older build.
  executablePath: `${process.env.HOME}/.cache/ms-playwright/chromium_headless_shell-1260/chrome-headless-shell-linux64/chrome-headless-shell`,
});
const page = await browser.newPage({
  viewport: { width: 390, height: 300 },
  deviceScaleFactor: 2,
  colorScheme: "dark",
});
const problems = [];
page.on("pageerror", (error) => problems.push(String(error)));

const shoot = async (query, path, height) => {
  await page.setViewportSize({ width: 390, height });
  await page.goto(url + query, { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(900);
  await page.screenshot({ path, fullPage: true });
};

const setup = ["q2a", "q2b", "q2c", "q4a", "q4b", "q4c"];
for (const name of setup)
  await shoot(`?pane=${name}`, `${out}/parts/${name}.png`, 600);
for (const name of ["q3a-device", "q3b-device"])
  await shoot(`?pane=${name}`, `${out}/parts/${name}.png`, 500);
for (const name of ["q1a", "q1b", "q1c", "q3a-admin", "q3b-admin"])
  await shoot(`?pane=${name}`, `${out}/parts/${name}.png`, 200);

const files = [
  "q1-admin-panels",
  "q2-device-dropdown",
  "q3-waiting-device",
  "q4-device-in-use",
];
for (const [place, file] of files.entries())
  await shoot(`?board=${place + 1}`, `${out}/${file}.png`, 300);

console.log(problems.join("\n") || "no page errors");
await browser.close();

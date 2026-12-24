/// <reference types="node" />
// What the desktop apps of the joined release run share: a point's result,
// sign-in, switching between the app's two windows and opening the launcher's
// Clipboard. run.sh sets the environment.
import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ASSISTANT } from "../../../../scripts/composed-cards-chat-steps";
import {
  bodyText,
  click,
  clickableXpath,
  clickHandle,
  element,
  env,
  findAll,
  first,
  HTTPS_PORT,
  KEYS,
  pressKeys,
  run,
  screenshot,
  session,
  sleep,
  typeInto,
  waitFor,
  wd,
} from "../../../../scripts/composed-cards-drive-tools";

// ---- The points

type Verdict = "PASS" | "FAIL" | "NOT RUN";

/** One point's line of the result table; run.sh reads these files. */
export function pointResult(point: number, verdict: Verdict, seen: string) {
  const folder = join(env("EVIDENCE"), "points");
  mkdirSync(folder, { recursive: true });
  const line = `${verdict}\t${seen.replace(/\s+/g, " ").slice(0, 400)}\n`;
  writeFileSync(join(folder, String(point)), line);
}

/** Runs one point: it passes with what was seen, or fails with why. */
export async function point(number: number, body: () => Promise<string>) {
  let verdict: Verdict = "PASS";
  let seen: string;
  try {
    seen = await body();
  } catch (error) {
    verdict = "FAIL";
    seen = String(error);
  }
  try {
    await screenshot(`point-${number}`);
  } catch (error) {
    verdict = "FAIL";
    seen += ` [no picture: ${String(error)}]`;
  }
  pointResult(number, verdict, seen);
  console.log(`[point ${number}] ${verdict} ${seen}`);
}

// ---- Sign-in

const mails = () =>
  readdirSync(env("MAIL_DIR")).filter((name) => name.startsWith("mail-"));

/** From a fresh app to the Overview, as this device of the person. */
export async function signIn(deviceName: string) {
  await click("Get started");
  // The server search may find nothing: then the address field is already
  // shown, otherwise the link opens it. The search can answer late.
  await waitFor("the address field", async () => {
    const link = await first(clickableXpath("Type the address"));
    if (link) await clickHandle(link);
    return first(
      "//input[@aria-label='Server address' or @placeholder='Server address']" +
        "|//label[normalize-space(.)='Server address']/following::input[1]",
    );
  });
  await typeInto("Server address", `localhost:${HTTPS_PORT}`);
  await click("Continue");
  const before = mails().length;
  await typeInto("Email", env("EMAIL"));
  await click("Continue");
  const code = await waitFor(
    "the sign-in mail",
    async () => {
      const files = mails();
      if (files.length <= before) return null;
      const mail = readFileSync(
        join(env("MAIL_DIR"), `mail-${files.length}.txt`),
        "utf8",
      );
      return mail.match(/sign-in code: (\d{6})/)?.[1];
    },
    60,
  );
  // The code's input is invisible (boxes are drawn over it): focus it and
  // send the keys to it.
  const input = await waitFor(
    "the code input",
    async () => (await findAll("css selector", "input[aria-label='Code']"))[0],
  );
  await run("arguments[0].focus()", element(input));
  for (const digit of code) await pressKeys(digit);
  await sleep(500);
  // The code may continue by itself on the sixth digit.
  const next = await first(clickableXpath("Continue"));
  if (next) await clickHandle(next);
  await typeInto("Device name", deviceName);
  await click("Continue");
  // With a microphone the app offers to learn the person's voice first.
  await waitFor(
    "the Overview",
    async () => {
      const later = await first(clickableXpath("Not now"));
      if (later) await clickHandle(later);
      return (await bodyText()).includes(`Talk to ${ASSISTANT}`);
    },
    60,
  );
}

// ---- The two windows: "main" and "launcher", on one WebDriver session

type Which = "main" | "launcher";

export async function switchTo(which: Which) {
  const handles = await wd<string[]>("GET", session("/window/handles"));
  for (const handle of handles) {
    await wd("POST", session("/window"), { handle });
    const search = await run<string>("return window.location.search");
    if (search.includes("window=launcher") === (which === "launcher")) return;
  }
  throw new Error(`no ${which} window among ${handles.length}`);
}

const launcherShown = () =>
  spawnSync(env("XDOTOOL"), [
    "search",
    "--onlyvisible",
    "--name",
    "^Heem launcher$",
  ]).status === 0;

/**
 * Esc until the launcher has hidden, then back to the main window, which gets
 * the keyboard again, as when the person clicks into it.
 */
export async function closeLauncher() {
  await waitFor("the launcher to close", async () => {
    if (!launcherShown()) return true;
    await switchTo("launcher");
    await pressKeys(KEYS.escape);
    await sleep(700);
    return !launcherShown();
  });
  await switchTo("main");
  const focused = spawnSync(env("XDOTOOL"), [
    ...["search", "--onlyvisible", "--name", "^Heem$"],
    ...["windowactivate", "--sync"],
  ]);
  if (focused.status !== 0) throw new Error("no main window to go back to");
}

/** The text point 1 copies: both apps know it from the run folder's name. */
export const clipboardToken = () => env("RUN_FOLDER").split(".").at(-1) ?? "";
export const clipboardText = () => `Joined clipboard ${clipboardToken()}`;

/** Opens the launcher with its global key and goes to All, then Clipboard. */
export async function openLauncherClipboard() {
  await waitFor(
    "the launcher window",
    async () => {
      if (!launcherShown()) {
        spawnSync(env("XDOTOOL"), ["key", "ctrl+space"]);
        await sleep(3000);
      }
      return launcherShown();
    },
    30,
  );
  await switchTo("launcher");
  await click("All");
  const tile = await waitFor("the Clipboard tile", async () =>
    (await findAll("css selector", "[data-tile='clipboard']")).at(0),
  );
  await clickHandle(tile);
  await waitFor("the Clipboard view", async () =>
    (
      await findAll(
        "css selector",
        "input[placeholder='Search what you copied']",
      )
    ).at(0),
  );
}

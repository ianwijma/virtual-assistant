/// <reference types="node" />
// Drives the desktop and admin panel proof of "Accents of the household and a
// device" (clauses B) and "Quiet states in the apps" (clauses A) with no
// person. Run by scripts/quiet-accents-desktop-proof.sh, which starts the
// server, two tauri-drivers and sets the environment.
//
// Two real desktop apps are paired: "desk" is the one that is changed, "den"
// always follows the household, so "only this desktop" can be seen.
//
// Each clause passes or fails on its own, with a picture of every step. The
// result is written to EVIDENCE/drive-clauses.txt.
//
// BEFORE=1: the server, the panel and the app are builds from before the two
// packages. Only the "before" pictures are taken.
import {
  clause,
  clockOf,
  DesktopApp,
  deviceAccent,
  ESCAPE,
  endOwnServer,
  env,
  householdAccent,
  must,
  openPanel,
  type Panel,
  panelShot,
  panelSignIn,
  rows,
  sleep,
  startServer,
  stopServer,
  waitFor,
  writeClauses,
} from "./quiet-accents-desktop-tools";

const desk = new DesktopApp(env("DRIVER_URL"), "proof-desk");
const den = new DesktopApp(env("DRIVER_URL_TWO"), "proof-den");
let panel: Panel;

const AWAY = "Home cannot be reached";
const HARD_TO_READ = "Text may be hard to read in these colours.";
const LIST = "Proof groceries";
const said = (value: unknown) => JSON.stringify(value);

const byDesk = (file: string) => desk.shot(file);
const byPanel = (file: string) => panelShot(panel, file);

// ---- The panel's Appearance page

const swatch = (name: string) =>
  panel.page.getByRole("radio", { name, exact: true });
const panelSave = () =>
  panel.page.getByRole("button", { name: "Save", exact: true });

async function saveInPanel() {
  await panelSave().click();
  await panelSave().waitFor({ state: "hidden" });
}

// ---- The desktop's Accent page

const swatchXpath = (name: string) =>
  `//label[span[normalize-space(.)='${name}']]//button[@role='radio']`;
const choiceXpath = (title: string) =>
  `//label[@data-choice][contains(., '${title}')]`;
const pairXpath = (pair: string) =>
  `//button[@role='radio'][@aria-label='${pair}']`;

async function openAccentPage(app: DesktopApp) {
  await app.click("Settings");
  await app.click("Look");
}

async function toAccentPage(app: DesktopApp) {
  await openAccentPage(app);
  await app.clickXpath(
    "//button[contains(., 'Accent')]|//*[@role='button'][contains(., 'Accent')]",
    "the Accent row",
  );
  await app.waitText("Only this device.");
}

async function saveOnDesk() {
  await desk.click("Save");
  await waitFor("the save bar to go", async () => !(await desk.has("Save")));
}

/** Back from Settings to the screens. */
async function leaveSettings(app: DesktopApp) {
  const open = () => app.first("//nav[@aria-label='Settings groups']");
  await waitFor("Settings to close", async () => {
    if (!(await open())) return true;
    // A failed clause can leave a change that is not saved.
    if (await app.has("Discard")) await app.click("Discard");
    await app.press(ESCAPE);
    await sleep(500);
    return !(await open());
  });
}

const handleCentre = (which: "main" | "second") =>
  desk.run<{ x: number; y: number; ringX: number; ringY: number; hue: number }>(
    `const handle = document.querySelector("[data-handle='" + arguments[0] + "']");
     handle.scrollIntoView({ block: "center" });
     const box = handle.getBoundingClientRect();
     const ring = handle.parentElement.getBoundingClientRect();
     return { x: box.x + box.width / 2, y: box.y + box.height / 2,
       ringX: ring.x + ring.width / 2, ringY: ring.y + ring.height / 2,
       hue: Number(handle.getAttribute("aria-valuenow")) };`,
    which,
  );

/** The points on the way round the ring from one hue to another. */
function arc(
  centre: { x: number; y: number },
  radius: number,
  from: number,
  to: number,
) {
  return Array.from({ length: 9 }, (_, step) => {
    const angle = ((from + ((to - from) * step) / 8) * Math.PI) / 180;
    return {
      x: centre.x + radius * Math.sin(angle),
      y: centre.y - radius * Math.cos(angle),
    };
  });
}

async function accents() {
  await clause(
    "B1a the Appearance page has the picker and the preview on all four devices",
    async () => {
      const { page } = panel;
      await page
        .getByRole("button", { name: "Appearance", exact: true })
        .first()
        .click();
      await page.getByText("Household accent", { exact: true }).waitFor();
      await page.getByText("Preview, on all four devices").waitFor();
      must(
        (await swatch("Tide").getAttribute("aria-checked")) === "true",
        "Tide is not the chosen accent of a new household",
      );
      await panelShot(panel, "b1-01-panel-appearance-before-tide");
      await desk.shot("b1-02-desk-before-tide");
      await den.shot("b1-03-den-before-tide");
      const colours = [await desk.accent(), await den.accent()];
      must(
        colours.every((one) => one.onRoot === "accent-tide"),
        `the desktops do not start on Tide: ${said(colours)}`,
      );
      return `household ${said(householdAccent()?.accent_name ?? null)}, desktops on Tide`;
    },
    byPanel,
  );

  await clause(
    "B1b an admin saves another accent and the desktops that follow show it",
    async () => {
      await swatch("Ember").click();
      await panelShot(panel, "b1-04-panel-ember-chosen-not-saved");
      must(
        (await desk.accent()).onRoot === "accent-tide",
        "the desktop changed before the save",
      );
      await saveInPanel();
      const shown = [
        await desk.waitAccent("accent-ember"),
        await den.waitAccent("accent-ember"),
      ];
      await panelShot(panel, "b1-05-panel-appearance-after-ember");
      await desk.shot("b1-06-desk-after-ember");
      await den.shot("b1-07-den-after-ember");
      const kept = householdAccent();
      must(kept.accent_name === "ember", `the server keeps ${said(kept)}`);
      // Not a point of the package: what the panel itself is drawn in.
      await panel.page.reload();
      await panel.page.getByRole("heading", { name: "People" }).waitFor();
      await panelShot(panel, "b1-08-panel-itself-after-ember");
      const own = await panel.page.evaluate(
        `getComputedStyle(document.documentElement).getPropertyValue("--accent")`,
      );
      return `server keeps ember; desk paints ${shown[0].colour}, den ${shown[1].colour}; the panel's own --accent is ${own}`;
    },
    byPanel,
  );

  await clause(
    "B2a a person changes the accent of this desktop and only it changes",
    async () => {
      await openAccentPage(desk);
      await desk.waitText("Follows the household (Ember)");
      await desk.shot("b2-01-desk-look-follows-ember");
      await desk.clickXpath(
        "//button[contains(., 'Accent')]",
        "the Accent row",
      );
      await desk.waitText("Only this device.");
      await desk.waitText("This desktop");
      await desk.shot("b2-02-desk-accent-before-follows");
      await desk.clickXpath(swatchXpath("Moss"));
      await desk.shot("b2-03-desk-moss-chosen-not-saved");
      await saveOnDesk();
      await desk.waitAccent("accent-moss");
      await desk.shot("b2-04-desk-accent-after-moss");
      await waitFor(
        "the device's accent on the server",
        async () => deviceAccent("proof-desk")?.accent_name === "moss",
      );
      // Time for a wrong change to reach the other desktop and the panel.
      await sleep(3000);
      must(
        householdAccent().accent_name === "ember",
        `the household's accent is now ${said(householdAccent())}`,
      );
      must(
        (await den.accent()).onRoot === "accent-ember",
        `the other desktop shows ${said(await den.accent())}`,
      );
      must(
        !deviceAccent("proof-den")?.accent_name,
        "the other desktop has an accent of its own",
      );
      await leaveSettings(desk);
      await desk.shot("b2-05-desk-overview-moss");
      await den.shot("b2-06-den-still-ember");
      await panel.page.reload();
      await panel.page
        .getByRole("button", { name: "Appearance", exact: true })
        .first()
        .click();
      await swatch("Ember").waitFor();
      must(
        (await swatch("Ember").getAttribute("aria-checked")) === "true",
        "the panel does not show Ember for the household",
      );
      await panelShot(panel, "b2-07-panel-household-still-ember");
      return "server: desk moss, household ember, den none";
    },
    byDesk,
  );

  await clause(
    "B2b Follow the household brings the household's accent back",
    async () => {
      await toAccentPage(desk);
      await desk.clickXpath(choiceXpath("Follow the household"));
      await desk.shot("b2-08-desk-follow-chosen-not-saved");
      await saveOnDesk();
      await desk.waitAccent("accent-ember");
      await waitFor(
        "the device's accent to go on the server",
        async () => !deviceAccent("proof-desk")?.accent_name,
      );
      await desk.shot("b2-09-desk-follows-again-ember");
      return "server: desk none; the desktop shows ember";
    },
    byDesk,
  );

  await clause(
    "B3a the panel's chooser: a pair, then an own pair made on the wheel, saved and shown",
    async () => {
      const { page } = panel;
      await panelShot(panel, "b3-01-panel-chooser-before");
      await swatch("#0F7B8A and #F2C14E").click();
      await page.getByText("Checked: text stays readable").waitFor();
      await panelShot(panel, "b3-02-panel-pair-chosen");
      await saveInPanel();
      const pair = householdAccent();
      must(
        pair.accent_name === "own" && pair.first_light === "#0f7b8a",
        `the server keeps ${said(pair)}`,
      );
      await desk.waitAccent("#0f7b8a");
      await den.waitAccent("#0f7b8a");
      await den.shot("b3-03-den-shows-household-pair");

      await page.getByText("Make your own").click();
      const main = page.getByRole("slider", { name: "Main colour" });
      await main.scrollIntoViewIfNeeded();
      await panelShot(panel, "b3-04-panel-wheel-open");
      // By the keyboard here, by the pointer on the desktop. To a hue on which
      // text stays readable: 285.
      await main.focus();
      for (let press = 0; press < 14; press += 1)
        await page.keyboard.press("Shift+ArrowRight");
      await page.getByRole("slider", { name: "Second colour" }).focus();
      for (let press = 0; press < 3; press += 1)
        await page.keyboard.press("Shift+ArrowRight");
      await page.getByText("Checked: text stays readable").waitFor();
      await page.evaluate("window.scrollTo(0, document.body.scrollHeight)");
      await panelShot(panel, "b3-05-panel-own-made");
      // Not points of the package: where the handles and the save bar stand.
      const places = await page.evaluate(
        `(() => {
          const bar = document.querySelector("[data-save-bar]").getBoundingClientRect();
          return [...document.querySelectorAll("[data-handle]")].map((handle) => {
            const box = handle.getBoundingClientRect();
            const ring = handle.parentElement.getBoundingClientRect();
            const x = box.x + box.width / 2, y = box.y + box.height / 2;
            const top = document.elementFromPoint(x, y);
            return {
              handle: handle.dataset.handle,
              fromCentre: Math.round(Math.hypot(x - ring.x - ring.width / 2, y - ring.y - ring.height / 2)),
              margin: getComputedStyle(handle).margin,
              underSaveBar: !!top?.closest("[data-save-bar]"),
              saveBarTop: Math.round(bar.top), ringBottom: Math.round(ring.bottom),
            };
          });
        })()`,
      );
      console.log(`[note] the panel's wheel: ${said(places)}`);
      await saveInPanel();
      const own = householdAccent();
      must(
        own.accent_name === "own" &&
          own.first_light !== "#0f7b8a" &&
          own.first_light !== own.first_dark &&
          Boolean(own.second_light && own.second_dark),
        `the server keeps ${said(own)}`,
      );
      await den.waitAccent(String(own.first_light));
      await desk.waitAccent(String(own.first_light));
      await panel.page.evaluate("window.scrollTo(0, 0)");
      await panelShot(panel, "b3-06-panel-own-saved");
      await den.shot("b3-07-den-shows-household-own");
      return `server keeps ${said(own)}; both desktops show it`;
    },
    byPanel,
  );

  await clause(
    "B3b the panel says when text may be hard to read, and the pair can be kept",
    async () => {
      const { page } = panel;
      const warning = page.getByText(HARD_TO_READ);
      must((await warning.count()) === 0, "the warning shows already");
      await swatch("#D1495B and #EDAE49").click();
      await warning.first().waitFor();
      await warning.first().scrollIntoViewIfNeeded();
      await panelShot(panel, "b3-08-panel-hard-to-read");
      await saveInPanel();
      must(
        householdAccent().first_light === "#d1495b",
        `the server keeps ${said(householdAccent())}`,
      );
      // Back to a built-in accent, for the desktop's own steps.
      await swatch("Ember").click();
      await warning.first().waitFor({ state: "detached" });
      await saveInPanel();
      await desk.waitAccent("accent-ember");
      return "the warning came with #D1495B, the pair was saved, and the warning went with Ember";
    },
    byPanel,
  );

  await clause(
    "B3c the desktop's chooser: a pair, then an own pair made on the wheel, saved and shown",
    async () => {
      if (!(await desk.text()).includes("Only this device."))
        await toAccentPage(desk);
      await desk.shot("b3-09-desk-chooser-before");
      await desk.clickXpath(pairXpath("#3B4CCA and #F28BB3"));
      await desk.waitText("Checked: text stays readable");
      await desk.shot("b3-10-desk-pair-chosen");
      await saveOnDesk();
      await desk.waitAccent("#3b4cca");
      await waitFor(
        "the pair on the server",
        async () => deviceAccent("proof-desk")?.first_light === "#3b4cca",
      );
      await desk.shot("b3-11-desk-pair-saved");
      await leaveSettings(desk);
      await desk.shot("b3-11b-desk-overview-pair");
      await toAccentPage(desk);

      await desk.click("Make your own");
      await waitFor("the wheel", () =>
        desk.first("//*[@role='slider'][@aria-label='Main colour']"),
      );
      const at = await handleCentre("main");
      await desk.shot("b3-12-desk-wheel-open");
      const radius = Math.hypot(at.x - at.ringX, at.y - at.ringY);
      await desk.drag(
        // Within the hues that stay readable: when the warning comes, the page
        // moves under the pointer (a fault, filed with this proof).
        arc({ x: at.ringX, y: at.ringY }, radius, at.hue, at.hue - 60),
      );
      // The page can still be drawing the last moves.
      const purple = (at.hue + 300) % 360;
      await waitFor(
        `the handle to go from ${at.hue} to ${purple}`,
        async () => {
          const { hue } = await handleCentre("main");
          return Math.abs(hue - purple) <= 3;
        },
        10,
      );
      await desk.waitText("Checked: text stays readable");
      await desk.shot("b3-13-desk-own-dragged");
      await saveOnDesk();
      const own = await waitFor("the own pair on the server", async () => {
        const kept = deviceAccent("proof-desk");
        return kept?.accent_name === "own" && kept.first_light !== "#3b4cca"
          ? kept
          : null;
      });
      await desk.waitAccent(String(own.first_light));
      await desk.waitText("Your own");
      await desk.run(
        `document.querySelector("[data-handle='main']").scrollIntoView({ block: "end" });`,
      );
      await desk.shot("b3-14-desk-own-saved");
      await leaveSettings(desk);
      await desk.shot("b3-15-desk-overview-own");
      await den.shot("b3-16-den-still-ember");
      must(
        householdAccent().accent_name === "ember" &&
          (await den.accent()).onRoot === "accent-ember",
        "the household or the other desktop changed too",
      );
      return `server keeps ${said(own)} for the desk only; household ember`;
    },
    byDesk,
  );

  await clause(
    "B3d the desktop says when text may be hard to read, and the pair can be kept",
    async () => {
      await toAccentPage(desk);
      must(
        !(await desk.text()).includes(HARD_TO_READ),
        "the warning shows already",
      );
      await desk.clickXpath(pairXpath("#D1495B and #EDAE49"));
      await desk.waitText(HARD_TO_READ);
      await desk.shot("b3-17-desk-hard-to-read");
      await saveOnDesk();
      await waitFor(
        "the pair on the server",
        async () => deviceAccent("proof-desk")?.first_light === "#d1495b",
      );
      await desk.shot("b3-18-desk-hard-to-read-kept");
      // The desk follows again, for the quiet states.
      await desk.clickXpath(choiceXpath("Follow the household"));
      await saveOnDesk();
      await desk.waitAccent("accent-ember");
      await leaveSettings(desk);
      return "the warning came with #D1495B and the pair was saved";
    },
    byDesk,
  );
}

// ---- Quiet states

const itemsOnServer = () =>
  rows(
    "select item_text, ticked from list_items join lists using (list_id) where list_name = ? order by position",
    LIST,
  );

const ticked = (text: string) =>
  desk.run<boolean | null>(
    `const box = document.querySelector('input[aria-label=' + JSON.stringify(arguments[0]) + ']');
     return box ? box.checked : null;`,
    text,
  );

const press = (text: string) =>
  desk.run(
    `document.querySelector('input[aria-label=' + JSON.stringify(arguments[0]) + ']').click();`,
    text,
  );

/** The banner's sentence, or null. */
const bar = async () =>
  (await desk.text()).match(/Home cannot be reached\.[^\n]*/)?.[0] ?? null;

// The Timers page draws its chip in capitals.
const count = async () =>
  (await desk.text()).match(/\d+ changes? waiting/i)?.[0].toLowerCase() ?? null;

/** Presses Try again. The bar can go by itself at the same moment. */
const tryAgain = () => desk.click("Try again").catch(() => undefined);

const marks = async () =>
  (await desk.text()).split("Waiting to send").length - 1;

/** Whether the text stands on the same line as the heading, to its right. */
const besideHeading = (heading: string, pattern: string) =>
  desk.run<boolean>(
    `const shown = (n) => n.getBoundingClientRect().height > 0;
     const heading = [...document.querySelectorAll("body *")].find((n) =>
       shown(n) && n.children.length === 0 && n.textContent.trim() === arguments[0] &&
       !n.closest("button, a"));
     const chip = [...document.querySelectorAll("span")].find((n) =>
       shown(n) && new RegExp("^" + arguments[1] + "$").test(n.textContent.trim()));
     if (!heading || !chip) return false;
     const a = heading.getBoundingClientRect();
     const b = chip.getBoundingClientRect();
     return b.left >= a.left && b.top < a.bottom && b.bottom > a.top;`,
    heading,
    pattern,
  );

/** Waits until the clock shows a later minute than at this moment. */
async function pastTheMinuteOf(moment: Date) {
  const nextMinute = (Math.floor(moment.getTime() / 60_000) + 1) * 60_000;
  await sleep(Math.max(0, nextMinute - Date.now()));
}

/** The bar's time is the minute the connection was lost (it takes a moment). */
function barHasTimeOf(sentence: string, stopped: Date) {
  const possible = [0, 5000].map((ms) =>
    clockOf(new Date(stopped.getTime() + ms)),
  );
  const time = sentence.match(/Showing the copy from (\d\d:\d\d)\./)?.[1] ?? "";
  must(
    possible.includes(time),
    `the bar says "${sentence}" and home went away at ${possible[0]}`,
  );
  return time;
}

async function makeList() {
  await desk.click("Lists");
  await desk.click("New list");
  await desk.typeInto("Name", LIST);
  await desk.click("Create");
  await desk.waitText(LIST);
  await desk.clickXpath(
    `//button[contains(., '${LIST}')]|//*[@role='option'][contains(., '${LIST}')]`,
    "the new list",
  );
  await desk.waitText("Nothing on this list yet.");
  await desk.shot("a1-01-desk-empty-list");
  await desk.click("Add an item");
  for (const item of ["Milk", "Bread"]) {
    await desk.typeInto("Add an item", item, true);
    await desk.waitText(item);
  }
  await desk.press(ESCAPE);
  await waitFor(
    "the items on the server",
    async () => itemsOnServer().length === 2,
  );
}

async function quietStates() {
  await leaveSettings(desk);
  let stopped = new Date();
  await clause(
    "A0 a list with two items, home reached",
    async () => {
      await makeList();
      await desk.shot("a1-02-desk-before-home-reached");
      must((await bar()) === null, "the bar shows while home is reached");
      must((await marks()) === 0, "a mark shows while home is reached");
      return `server: ${said(itemsOnServer())}`;
    },
    byDesk,
  );
  await panel.page
    .getByRole("button", { name: "People", exact: true })
    .first()
    .click();
  await panelShot(panel, "a5-01-panel-before-home-reached");

  await clause(
    "A1 the bar with the time of the saved copy shows while home is away",
    async () => {
      stopped = await stopServer();
      const sentence = await waitFor("the bar", bar, 40);
      const time = barHasTimeOf(sentence, stopped);
      await desk.shot("a1-03-desk-home-away");
      // A minute later it is still the time of the copy, not the clock.
      await pastTheMinuteOf(new Date(stopped.getTime() + 5000));
      const later = (await bar()) ?? "";
      barHasTimeOf(later, stopped);
      return `stopped ${clockOf(stopped)}, the bar says ${time}, and still at ${clockOf(new Date())}`;
    },
    byDesk,
  );

  await clause(
    "A5a the panel says that home cannot be reached and shows no saved copy",
    async () => {
      const { page } = panel;
      await page.getByText(AWAY).waitFor();
      await panelShot(panel, "a5-02-panel-home-away");
      const visible = (await page.locator("body").innerText())
        .replace(/\s+/g, " ")
        .trim();
      must(
        visible === "Home cannot be reached. Try again",
        `the panel shows "${visible.slice(0, 200)}"`,
      );
      return `the whole page says "${visible}"`;
    },
    byPanel,
  );

  await clause(
    "A2a changes made meanwhile show Waiting to send and are counted",
    async () => {
      await press("Milk");
      await desk.waitText("Waiting to send");
      await waitFor(
        "the count",
        async () => (await count()) === "1 change waiting",
      );
      must((await ticked("Milk")) === true, "Milk is not ticked");
      await desk.shot("a2-01-desk-one-waiting");
      await desk.click("Add an item");
      await desk.typeInto("Add an item", "Eggs", true);
      await desk.press(ESCAPE);
      await waitFor(
        "the count of two",
        async () => (await count()) === "2 changes waiting",
      );
      must(
        await besideHeading(LIST, "2 changes waiting"),
        "the count is not beside the open list's title",
      );
      const markCount = await marks();
      must(markCount >= 2, `${markCount} marks for two changes`);
      await desk.shot("a2-02-desk-two-waiting");
      await desk.click("Timers");
      await desk.click("New");
      await desk.click("Alarm");
      await desk.setField(
        "Time",
        clockOf(new Date(Date.now() - 2 * 3_600_000)),
      );
      await desk.setField("Name", "Proof alarm");
      await desk.click("Save");
      await desk.waitText("Proof alarm");
      await waitFor(
        "the count of three",
        async () => (await count()) === "3 changes waiting",
      );
      await desk.shot("a2-03-desk-alarm-waiting");
      await desk.click("Overview");
      await waitFor(
        "the count on the Overview",
        async () => (await count()) === "3 changes waiting",
      );
      await desk.shot("a2-04-desk-overview-three-waiting");
      const kept = itemsOnServer();
      must(
        kept.length === 2 && kept.every((item) => item.ticked === 0),
        `the stopped server's database has ${said(kept)}`,
      );
      return `${markCount} marks on the list, "3 changes waiting"; the stopped server still has ${said(kept)}`;
    },
    byDesk,
  );

  await clause(
    "A4 closed and opened again while home is away, the bar still has the right time",
    async () => {
      await desk.close();
      await pastTheMinuteOf(new Date());
      await desk.open();
      const sentence = await waitFor("the bar after the start", bar, 60);
      const time = barHasTimeOf(sentence, stopped);
      const now = clockOf(new Date());
      must(
        now !== time,
        "the clock is still in the same minute: proves nothing",
      );
      await desk.shot("a4-01-desk-reopened-overview");
      await desk.click("Lists");
      await desk.clickXpath(
        `//button[contains(., '${LIST}')]|//*[@role='option'][contains(., '${LIST}')]`,
        "the list",
      );
      await desk.waitText("Eggs");
      await waitFor("the marks", async () => (await marks()) >= 2);
      must((await count()) === "3 changes waiting", `count: ${await count()}`);
      await desk.shot("a4-02-desk-reopened-list");
      return `opened at ${now}, the bar says ${time}; the marks and "3 changes waiting" are still there`;
    },
    byDesk,
  );

  await clause(
    "A3 the bar and the marks go once home is back and the changes are on the server",
    async () => {
      await startServer();
      if (await desk.has("Try again")) await tryAgain();
      await desk.waitNoText(AWAY, 60);
      await desk.waitNoText("Waiting to send", 60);
      await waitFor("the count to go", async () => (await count()) === null);
      await desk.shot("a3-01-desk-home-back");
      const kept = await waitFor("the changes on the server", async () => {
        const items = itemsOnServer();
        return items.length === 3 ? items : null;
      });
      must(
        kept.some((item) => item.item_text === "Milk" && item.ticked === 1) &&
          kept.some((item) => item.item_text === "Eggs"),
        `the server has ${said(kept)}`,
      );
      const alarms = rows(
        "select label, timer_kind from timers where label = 'Proof alarm'",
      );
      must(alarms.length === 1, `the server has ${said(alarms)}`);
      await desk.click("Timers");
      await desk.waitText("Proof alarm");
      await desk.shot("a3-02-desk-timers-home-back");
      // The other desktop has them too: from the server, not from the desk.
      await den.click("Lists");
      await den.clickXpath(
        `//button[contains(., '${LIST}')]|//*[@role='option'][contains(., '${LIST}')]`,
        "the list on the other desktop",
      );
      await den.waitText("Eggs");
      await den.shot("a3-03-den-has-the-changes");
      return `server: ${said(kept)}, ${said(alarms)}`;
    },
    byDesk,
  );

  await clause(
    "A5b the panel works again once home is back",
    async () => {
      const { page } = panel;
      await page.getByText(AWAY).waitFor({ state: "hidden", timeout: 60_000 });
      await page
        .getByRole("button", { name: "Devices", exact: true })
        .first()
        .click();
      await page.getByText("proof-desk").first().waitFor();
      await panelShot(panel, "a5-03-panel-home-back");
      return "the panel came back by itself and lists the devices of the server";
    },
    byPanel,
  );

  await clause(
    "A2b with no list left, the count sits beside the title Lists",
    async () => {
      await desk.click("Lists");
      const names = rows("select list_name from lists").map((row) =>
        String(row.list_name),
      );
      await stopServer();
      await waitFor("the bar", bar, 40);
      for (const _ of names) {
        await desk.click("List menu");
        await desk.click("Delete");
        await sleep(1000);
      }
      await desk.waitText("No lists yet.");
      const words = `${names.length} change${names.length === 1 ? "" : "s"} waiting`;
      await desk.waitText(words);
      await desk.shot("a2-05-desk-count-beside-lists");
      must(
        await besideHeading("Lists", words),
        `"${words}" is not beside the title Lists`,
      );
      await startServer();
      if (await desk.has("Try again")) await tryAgain();
      await desk.waitNoText(AWAY, 60);
      await waitFor(
        "the count to go",
        async () => (await count()) === null,
        60,
      );
      await waitFor(
        "the lists gone on the server",
        async () => rows("select list_id from lists").length === 0,
      );
      await desk.shot("a2-06-desk-count-gone");
      return `deleted ${said(names)}: "${words}" beside Lists, gone once home was back`;
    },
    byDesk,
  );
}

// ---- Before the two packages

async function beforePictures() {
  await clause(
    "before the panel has no Appearance page",
    async () => {
      await panelShot(panel, "before-panel");
      return `Appearance buttons: ${await panel.page
        .getByRole("button", { name: "Appearance", exact: true })
        .count()}`;
    },
    byPanel,
  );
  await clause(
    "before the desktop's Look settings have no Accent page",
    async () => {
      await openAccentPage(desk);
      await desk.shot("before-desk-look");
      const has = (await desk.text()).includes("Accent");
      await leaveSettings(desk);
      return `"Accent" on the page: ${has}`;
    },
    byDesk,
  );
  await clause(
    "before nothing says that home is away or that a change waits",
    async () => {
      await desk.click("Lists");
      await desk.click("New list");
      await desk.typeInto("Name", LIST);
      await desk.click("Create");
      await desk.waitText(LIST);
      await desk.clickXpath(
        `//button[contains(., '${LIST}')]|//*[@role='option'][contains(., '${LIST}')]`,
        "the new list",
      );
      await desk.click("Add an item");
      for (const item of ["Milk", "Bread"]) {
        await desk.typeInto("Add an item", item, true);
        await desk.waitText(item);
      }
      await desk.press(ESCAPE);
      await stopServer();
      await sleep(8000);
      await press("Milk");
      await sleep(1500);
      await desk.shot("before-desk-home-away");
      await panelShot(panel, "before-panel-home-away");
      return `bar: ${await bar()}, marks: ${await marks()}, count: ${await count()}`;
    },
    byDesk,
  );
}

async function walk() {
  const before = process.env.BEFORE === "1";
  await desk.open();
  await clause(
    "0a a person signs in on the first desktop",
    async () => {
      await desk.signIn();
      return desk.deviceName;
    },
    byDesk,
  );
  if (!before) {
    await den.open();
    await clause(
      "0b and on a second one, which follows the household throughout",
      async () => {
        await den.signIn();
        return den.deviceName;
      },
      (file) => den.shot(file),
    );
  }
  panel = await openPanel();
  await clause(
    "0c the admin signs in to the panel in a browser",
    async () => {
      await panelSignIn(panel);
      return "chromium";
    },
    byPanel,
  );
  if (before) {
    await beforePictures();
    return;
  }
  await accents();
  await quietStates();
}

let passed = false;
try {
  await walk();
  passed = writeClauses();
} catch (error) {
  console.error(`[drive] stopped: ${String(error)}`);
  writeClauses(error);
} finally {
  await desk.close();
  await den.close();
  await panel?.browser.close().catch(() => undefined);
  endOwnServer();
  process.exitCode = passed ? 0 : 1;
}

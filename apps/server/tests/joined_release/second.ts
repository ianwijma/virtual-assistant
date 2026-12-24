/// <reference types="node" />
// The second desktop app of the joined release run, the same person's other
// computer (point 1). It signs in, waits on the launcher's Clipboard and sees
// the item the first app sends arrive. desktop.ts reads the two files it
// writes: it starts its own sign-in only after this one, as both read the
// newest sign-in mail.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  bodyText,
  closeApp,
  env,
  openApp,
  screenshot,
  waitFor,
} from "../../../../scripts/composed-cards-drive-tools";
import { clipboardText, openLauncherClipboard, signIn } from "./app";

const ready = env("SECOND_READY_FILE");
const arrived = join(env("RUN_FOLDER"), "second-arrived");
const notice = `${env("FIRST_DEVICE_NAME")} sent you an item.`;

try {
  await openApp();
  await signIn(env("DEVICE_NAME"));
  // The notice shows only while this view is open, and for 4 seconds.
  await openLauncherClipboard();
  writeFileSync(ready, "ready");
  await waitFor(
    `"${notice}" with the text`,
    async () => {
      const text = await bodyText();
      return text.includes(notice) && text.includes(clipboardText());
    },
    300,
  );
  await screenshot("point-1-second");
  writeFileSync(arrived, "arrived");
  console.log(`[second] ${notice}`);
} catch (error) {
  console.error(`[second] stopped: ${String(error)}`);
  await screenshot("point-1-second").catch(() => {});
  // Whichever file desktop.ts waits for now says why.
  writeFileSync(ready, String(error));
  writeFileSync(arrived, String(error));
  process.exitCode = 1;
} finally {
  await closeApp();
}

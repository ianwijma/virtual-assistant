import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const src = fileURLToPath(new URL("./", import.meta.url));

/** The files and folders that a page in a browser uses too. */
const frame = [
  "AppFrame.tsx",
  "accent",
  "assistantWindow/assistantWindowSettings.ts",
  "assistantWindow/useAssistantWindowSettings.ts",
  "chat",
  "enrolment",
  "notificationHub.ts",
  "notifications",
  "phone",
  "platform",
  "rejectsDevice.ts",
  "screens",
  "settings",
  "setup",
  "tablet",
];
/** What lies in those folders and is of the installed app only. */
const clientOnly = ["chat/windowPeer.ts", "notifications/CardsRoot.tsx"];

function filesOf(path: string): string[] {
  if (/\.tsx?$/.test(path)) return [path];
  return readdirSync(`${src}${path}`, { withFileTypes: true }).flatMap(
    (entry) => {
      const inside = `${path}/${entry.name}`;
      if (entry.isDirectory())
        return entry.name === "preview" ? [] : filesOf(inside);
      return /(?<!\.test)\.tsx?$/.test(entry.name) ? [inside] : [];
    },
  );
}

test("the frame reaches the device only through its platform, never Tauri", () => {
  const files = frame.flatMap(filesOf).filter((it) => !clientOnly.includes(it));
  expect(files.length).toBeGreaterThan(frame.length);
  const found = files.flatMap((file) =>
    readFileSync(`${src}${file}`, "utf8")
      .split("\n")
      .filter((line) =>
        /@tauri-apps|__TAURI|__HEEM_|@heem\/bridge\/tauri/.test(line),
      )
      .map((line) => `${file}: ${line.trim()}`),
  );
  expect(found).toEqual([]);
});

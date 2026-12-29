import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path/posix";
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

const files = frame.flatMap(filesOf).filter((it) => !clientOnly.includes(it));

/** Tauri, and what the desktop and the Android shell add to the page. */
const ofTheApp =
  /@tauri-apps|__TAURI|__HEEM_|@heem\/bridge\/tauri|\.Heem[A-Z]|\bHeem[A-Z]\w*\??:/;

test("the frame reaches the device only through its platform, never Tauri", () => {
  expect(files.length).toBeGreaterThan(frame.length);
  const found = files.flatMap((file) =>
    readFileSync(`${src}${file}`, "utf8")
      .split("\n")
      .filter((line) => ofTheApp.test(line))
      .map((line) => `${file}: ${line.trim()}`),
  );
  expect(found).toEqual([]);
});

test("the frame imports no file of the installed app only", () => {
  const imports = files.flatMap((file) =>
    [
      ...readFileSync(`${src}${file}`, "utf8").matchAll(
        /\b(?:from|import)\s*\(?\s*"(\.[^"]+)"/g,
      ),
    ].map(([, path]) => ({ file, target: join(dirname(file), path) })),
  );
  expect(imports.length).toBeGreaterThan(files.length);
  const found = imports.filter(
    ({ target }) =>
      // Outside this folder are the packages.
      !target.startsWith("../") &&
      !["", ".ts", ".tsx", "/index.ts"].some((end) =>
        files.includes(`${target}${end}`),
      ),
  );
  expect(found).toEqual([]);
});

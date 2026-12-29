import { readdirSync, readFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const src = fileURLToPath(new URL("./", import.meta.url));

/** Every file of the package, with its tests and previews, but not this one. */
const files = readdirSync(src, { recursive: true, encoding: "utf8" }).filter(
  (file) => /\.\w+$/.test(file) && file !== basename(import.meta.url),
);

/** Tauri, and what the desktop and the Android shell add to the page. */
const ofTheApp =
  /@tauri-apps|__TAURI|__HEEM_|@heem\/bridge\/tauri|\.Heem[A-Z]|\bHeem[A-Z]\w*\??:/;

test("the frame reaches the device only through its platform, never Tauri", () => {
  expect(files).toContain("AppFrame.tsx");
  expect(files).toContain("tablet/preview/preview.tsx");
  const found = files.flatMap((file) =>
    readFileSync(`${src}${file}`, "utf8")
      .split("\n")
      .filter((line) => ofTheApp.test(line))
      .map((line) => `${file}: ${line.trim()}`),
  );
  expect(found).toEqual([]);
});

test("the package depends on no part of Tauri", () => {
  const manifest = readFileSync(`${src}../package.json`, "utf8");
  expect(manifest).toContain("@heem/app-frame");
  expect(manifest).not.toMatch(/tauri/i);
});

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/**
 * The version of Heem, from `[workspace.package]` in Cargo.toml: the one place
 * a release changes. The Vite configs put it in the pages they build.
 */
export function heemVersion(): string {
  const file = fileURLToPath(new URL("../Cargo.toml", import.meta.url));
  const version = /\[workspace\.package\]\s+version = "([^"]+)"/.exec(
    readFileSync(file, "utf8"),
  )?.[1];
  if (!version) throw new Error("Cargo.toml names no workspace version.");
  return version;
}

/** For the `define` of a Vite config. */
export const versionDefine = {
  __HEEM_VERSION__: JSON.stringify(heemVersion()),
};

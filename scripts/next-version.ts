// Works out the next version for the release workflow.
//
//   bun scripts/next-version.ts <patch|minor|major> <prerelease|release>
//
// Reads `version` under [workspace.package] in the root Cargo.toml and prints
// the next version. No dependencies.
//   prerelease (a release candidate):
//   1.2.3       + minor -> 1.3.0-rc.0
//   1.3.0-rc.0  + minor -> 1.3.0-rc.1   (same target: the next candidate)
//   1.3.0-rc.1  + major -> 2.0.0-rc.0   (a different target starts again)
//   release (stable):
//   1.2.3       + minor -> 1.3.0
//   1.3.0-rc.1  + minor -> 1.3.0        (the candidate becomes the release)
import { readFileSync } from "node:fs";
import { join } from "node:path";

const BUMPS = ["patch", "minor", "major"];
const RELEASE_TYPES = ["prerelease", "release"];
const SEMVER =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-rc\.(0|[1-9]\d*))?$/;

export function nextVersion(
  current: string,
  bump: string,
  releaseType: string,
): string {
  const m = SEMVER.exec(current);
  if (!m)
    throw new Error(`Current version "${current}" is not X.Y.Z or X.Y.Z-rc.N.`);
  if (!RELEASE_TYPES.includes(releaseType)) {
    throw new Error(
      `Unknown release type "${releaseType}". Use one of: ${RELEASE_TYPES.join(", ")}.`,
    );
  }
  if (!BUMPS.includes(bump)) {
    throw new Error(`Unknown bump "${bump}". Use one of: ${BUMPS.join(", ")}.`);
  }
  const [major, minor, patch] = [m[1], m[2], m[3]].map(Number);
  // The stable version this run is a candidate of. A candidate already is the
  // candidate of its own X.Y.Z when the bump fits it (as in semver's inc).
  const isRc = m[4] !== undefined;
  const target =
    bump === "major"
      ? isRc && minor === 0 && patch === 0
        ? [major, 0, 0]
        : [major + 1, 0, 0]
      : bump === "minor"
        ? isRc && patch === 0
          ? [major, minor, 0]
          : [major, minor + 1, 0]
        : isRc
          ? [major, minor, patch]
          : [major, minor, patch + 1];
  const targetStr = target.join(".");
  if (releaseType === "release") return targetStr;
  // A candidate of the same target: the next candidate.
  if (isRc && `${major}.${minor}.${patch}` === targetStr) {
    return `${targetStr}-rc.${Number(m[4]) + 1}`;
  }
  return `${targetStr}-rc.0`;
}

// `version = "..."` inside [workspace.package].
export function workspaceVersion(cargoToml: string): string {
  const section =
    /^\[workspace\.package\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m.exec(cargoToml);
  const v = section && /^version\s*=\s*"([^"]+)"/m.exec(section[1]);
  if (!v)
    throw new Error("No version under [workspace.package] in Cargo.toml.");
  return v[1];
}

if (import.meta.main) {
  try {
    const root = join(import.meta.dir, "..");
    const current = workspaceVersion(
      readFileSync(join(root, "Cargo.toml"), "utf8"),
    );
    console.log(
      nextVersion(current, process.argv[2] ?? "", process.argv[3] ?? ""),
    );
  } catch (e) {
    console.error(e instanceof Error ? e.message : e);
    process.exit(1);
  }
}

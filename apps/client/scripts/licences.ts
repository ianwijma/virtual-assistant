// Makes the licence list the production build ships: runs `xtask licences`
// (the same list as `just licences`) and puts licences.json in public/, which
// Vite copies into dist/. The file is not kept in git. A failure stops the
// build; it never falls back to the fixture.
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const clientRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const repositoryRoot = join(clientRoot, "..", "..");
const outDir = join(repositoryRoot, "target", "licences");

const run = Bun.spawnSync(
  ["cargo", "run", "-q", "-p", "heem-xtask", "--", "licences", "--out", outDir],
  { cwd: repositoryRoot, stdout: "inherit", stderr: "inherit" },
);
if (run.exitCode !== 0) {
  console.error("The licence list could not be made (see above).");
  process.exit(run.exitCode ?? 1);
}

mkdirSync(join(clientRoot, "public"), { recursive: true });
copyFileSync(
  join(outDir, "licences.json"),
  join(clientRoot, "public", "licences.json"),
);

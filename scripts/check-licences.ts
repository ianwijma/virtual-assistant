// Licence check for every installed npm package, transitive ones included.
// Run by `just licences`, after `cargo deny check`. No dependencies.
import { existsSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";

// Mirrors deny.toml. A new licence is added only after checking that it
// allows GPLv3 and use in hardware that is sold.
const ALLOWED = new Set([
  "MIT",
  "Apache-2.0",
  "BSD-3-Clause",
  "CDLA-Permissive-2.0",
  "ISC",
  "MPL-2.0",
  "Unicode-3.0",
  // Permissive licences that Storybook's tools and Motion bring in. Each
  // allows commercial use and is compatible with GPLv3.
  "0BSD",
  "BlueOak-1.0.0",
  "BSD-2-Clause",
]);

// Reviewed licences that are accepted for these packages only.
const ALLOWED_FOR: Record<string, string> = {
  // Fonts only: Inter and JetBrains Mono, see docs/design/technical/design-tokens.md.
  "@fontsource-variable/inter": "OFL-1.1",
  "@fontsource-variable/jetbrains-mono": "OFL-1.1",
  // Data only: caniuse-lite, a build tool's browser table that Storybook
  // brings in. It is not shipped. CC BY 4.0 allows commercial use and is
  // compatible with GPLv3; it asks for attribution.
  "caniuse-lite": "CC-BY-4.0",
};

// SPDX expression: OR binds looser than AND; parentheses are optional.
export function allowed(expr: string): boolean {
  const tokens = expr
    .replace(/([()])/g, " $1 ")
    .split(/\s+/)
    .filter(Boolean);
  let i = 0;
  const or = (): boolean => {
    let r = and();
    while (tokens[i] === "OR") {
      i++;
      const n = and();
      r = r || n;
    }
    return r;
  };
  const and = (): boolean => {
    let r = atom();
    while (tokens[i] === "AND") {
      i++;
      const n = atom();
      r = r && n;
    }
    return r;
  };
  // A term is `X` or `X WITH Y`; the whole string must be in ALLOWED.
  const atom = (): boolean => {
    const t = tokens[i++];
    if (t === "(") {
      const r = or();
      if (tokens[i++] !== ")") throw new Error("missing )");
      return r;
    }
    if (
      t === undefined ||
      t === ")" ||
      t === "OR" ||
      t === "AND" ||
      t === "WITH"
    ) {
      throw new Error("bad term");
    }
    if (tokens[i] === "WITH") {
      const exception = tokens[i + 1];
      if (
        exception === undefined ||
        ["(", ")", "AND", "OR", "WITH"].includes(exception)
      ) {
        throw new Error("bad exception");
      }
      i += 2;
      return ALLOWED.has(`${t} WITH ${exception}`);
    }
    return ALLOWED.has(t);
  };
  // A malformed expression is not allowed.
  try {
    const r = or();
    return r && i === tokens.length;
  } catch {
    return false;
  }
}

type Lic = string | { type?: string } | undefined;

function licenceOf(pkg: { license?: Lic; licenses?: Lic[] }): string {
  const one = (l: Lic) => (typeof l === "string" ? l : (l?.type ?? ""));
  if (pkg.license) return one(pkg.license);
  if (Array.isArray(pkg.licenses) && pkg.licenses.length > 0) {
    return pkg.licenses.map(one).filter(Boolean).join(" OR ");
  }
  return "";
}

const seen = new Set<string>();
const found = new Map<string, string>(); // name@version -> licence

// Where each package was found: inside another package's own node_modules
// (nested), or beside the others (top level, Bun's links included).
// For a nested one, the owners are the packages whose node_modules held it
// (null: the folder had no package.json).
const nestedOwners = new Map<string, Set<string | null>>();
const topIds = new Set<string>();

// nm is a node_modules directory (or a @scope directory inside one).
// owner is the name@version of the package that owns this node_modules
// folder, or null for the top level and for a folder without a manifest.
function walk(nm: string, owner: string | null = null, nested = false) {
  if (!existsSync(nm)) return;
  const real = realpathSync(nm);
  if (seen.has(real)) return;
  seen.add(real);
  for (const entry of readdirSync(nm)) {
    if (entry === ".bin") continue;
    const dir = join(nm, entry);
    if (entry.startsWith("@")) {
      walk(dir, owner, nested);
    } else if (entry === ".bun") {
      // Bun's store: .bun/<name@version>/node_modules/...
      for (const s of readdirSync(dir)) walk(join(dir, s, "node_modules"));
    } else {
      const file = join(dir, "package.json");
      let self: string | null = null;
      if (existsSync(file)) {
        const pkg = JSON.parse(readFileSync(file, "utf8"));
        if (pkg.name && pkg.version) {
          self = `${pkg.name}@${pkg.version}`;
        }
        if (self && !String(pkg.name).startsWith("@heem/")) {
          found.set(self, licenceOf(pkg));
          if (nested) {
            const set = nestedOwners.get(self) ?? new Set();
            nestedOwners.set(self, set.add(owner));
          } else {
            topIds.add(self);
          }
        }
      }
      walk(join(dir, "node_modules"), self, true);
    }
  }
}

walk("node_modules");

if (found.size === 0) {
  console.error("No npm packages found: run `bun install` first.");
  process.exit(1);
}

// Bun skips packages whose platform constraint it records as `none`, even with
// `--cpu='*' --os='*'`. Every locked package that is not installed is checked
// through the registry manifest of that exact version.
const locked = new Set<string>();
const lock = JSON.parse(
  readFileSync("bun.lock", "utf8").replace(/,(\s*[}\]])/g, "$1"),
);
for (const entry of Object.values<unknown[]>(lock.packages ?? {})) {
  const id = String(entry[0]);
  if (!id.includes("@workspace:")) locked.add(id);
}

let fetched = 0;
const failed: string[] = [];
for (const id of locked) {
  if (found.has(id)) continue;
  const at = id.lastIndexOf("@");
  const name = id.slice(0, at);
  const version = id.slice(at + 1);
  try {
    const res = await fetch(
      `https://registry.npmjs.org/${name.replace("/", "%2F")}/${version}`,
    );
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    found.set(id, licenceOf(await res.json()));
    fetched++;
    console.log(`  not installed, from the registry: ${id}: ${found.get(id)}`);
  } catch (e) {
    failed.push(`${id}: manifest not fetched (${e})`);
  }
}
if (failed.length > 0) {
  console.error(failed.join("\n"));
  process.exit(1);
}

const bad = [...found].filter(([id, l]) => {
  if (!l) return true;
  if (ALLOWED_FOR[id.slice(0, id.lastIndexOf("@"))] === l) return false;
  return !allowed(l);
});
if (bad.length > 0) {
  console.error("npm packages with a missing or disallowed licence:");
  for (const [name, l] of bad) console.error(`  ${name}: ${l || "(none)"}`);
  process.exit(1);
}
const installed = found.size - fetched;
console.log(
  `npm licences ok (installed ${installed}, fetched ${fetched}, total ${found.size}, locked ${locked.size})`,
);
// A package can carry copies of its own dependencies inside its tarball, at
// versions the lockfile does not name. Their licences are checked above; they
// are only listed here. Any other package that is not locked fails.
const extra = [...found.keys()].filter((id) => !locked.has(id));
// Allowed only inside the node_modules of a package that the lockfile names.
const bundled = extra.filter(
  (id) =>
    !topIds.has(id) &&
    [...(nestedOwners.get(id) ?? [])].every((o) => o !== null && locked.has(o)),
);
const stray = extra.filter((id) => !bundled.includes(id));
if (bundled.length > 0) {
  console.log(
    `  bundled inside a package, not in the lockfile: ${bundled.join(", ")}`,
  );
}
if (stray.length > 0) {
  console.error(`Installed but not in the lockfile: ${stray.join(", ")}`);
  process.exit(1);
}
const missing = [...locked].filter((id) => !found.has(id));
if (missing.length > 0) {
  console.error(`Locked packages not checked: ${missing.join(", ")}`);
  process.exit(1);
}

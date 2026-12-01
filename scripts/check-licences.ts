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
  "ISC",
  "MPL-2.0",
  "Unicode-3.0",
]);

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
      if (exception === undefined || exception === "(" || exception === ")") {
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

// nm is a node_modules directory (or a @scope directory inside one).
function walk(nm: string) {
  if (!existsSync(nm)) return;
  const real = realpathSync(nm);
  if (seen.has(real)) return;
  seen.add(real);
  for (const entry of readdirSync(nm)) {
    if (entry === ".bin") continue;
    const dir = join(nm, entry);
    if (entry.startsWith("@")) {
      walk(dir);
    } else if (entry === ".bun") {
      // Bun's store: .bun/<name@version>/node_modules/...
      for (const s of readdirSync(dir)) walk(join(dir, s, "node_modules"));
    } else {
      const file = join(dir, "package.json");
      if (existsSync(file)) {
        const pkg = JSON.parse(readFileSync(file, "utf8"));
        if (pkg.name && pkg.version && !String(pkg.name).startsWith("@heem/")) {
          found.set(`${pkg.name}@${pkg.version}`, licenceOf(pkg));
        }
      }
      walk(join(dir, "node_modules"));
    }
  }
}

walk("node_modules");

if (found.size === 0) {
  console.error("No npm packages found: run `bun install` first.");
  process.exit(1);
}

const bad = [...found].filter(([, l]) => !l || !allowed(l));
if (bad.length > 0) {
  console.error("npm packages with a missing or disallowed licence:");
  for (const [name, l] of bad) console.error(`  ${name}: ${l || "(none)"}`);
  process.exit(1);
}
console.log(`npm licences ok (${found.size} packages)`);

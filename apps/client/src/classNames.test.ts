import { type Dirent, readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { compile } from "tailwindcss";
import { parseSync } from "vite";
import { expect, test } from "vitest";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
const SKIPPED = ["node_modules", "dist", "target", "storybook-static", "gen"];

function sources(folder: string): string[] {
  return readdirSync(`${ROOT}${folder}`, { withFileTypes: true }).flatMap(
    (entry: Dirent) => {
      const path = `${folder}/${entry.name}`;
      if (entry.isDirectory()) {
        const skip = SKIPPED.includes(entry.name) || entry.name.startsWith(".");
        return skip ? [] : sources(path);
      }
      return /(?<!\.test)\.tsx?$/.test(entry.name) ? [path] : [];
    },
  );
}

// The words of every string and template in a file. A parser finds them, so
// comments, JSX text and apostrophes do not get in the way.
function words(path: string): string[] {
  const { program, errors } = parseSync(
    path,
    readFileSync(`${ROOT}${path}`, "utf8"),
  );
  if (errors.length) throw new Error(`${path}: ${errors[0]?.message}`);
  const found: string[] = [];
  JSON.stringify(program, (_, node) => {
    // The `easing` of an animation is CSS, such as "ease-out", not a class.
    if (node?.type === "Property" && node.key.name === "easing") return null;
    const text =
      node?.type === "Literal"
        ? node.value
        : node?.type === "TemplateElement"
          ? node.value.cooked
          : undefined;
    // Only words with a dash: prose holds words such as "blur".
    if (typeof text === "string") {
      found.push(...text.split(/\s+/).filter((word) => word.includes("-")));
    }
    // JSON has no BigInt.
    return typeof node === "bigint" ? null : node;
  });
  return found;
}

// The theme clears what Tailwind brings, so a class such as `h-28` makes no
// rule and nothing says so. A word that plain Tailwind builds and the theme
// does not is such a class.
test("every Tailwind class in the apps and packages is in the theme", async () => {
  const stock = readFileSync(
    createRequire(import.meta.url).resolve("tailwindcss/index.css"),
    "utf8",
  );
  const theme = readFileSync(
    `${ROOT}packages/tokens/generated/tailwind.css`,
    "utf8",
  );
  const places = new Map<string, Set<string>>();
  for (const path of [...sources("apps"), ...sources("packages")]) {
    for (const word of words(path)) {
      places.set(word, (places.get(word) ?? new Set()).add(path));
    }
  }
  expect(places.size).toBeGreaterThan(0);

  const plain = await compile(stock);
  const themed = await compile(`${stock}\n${theme}`);
  // build() keeps what it built before: a known word makes the CSS longer.
  let plainCss = plain.build([]);
  let themedCss = themed.build([]);
  const missing: string[] = [];
  for (const [word, paths] of places) {
    const nextPlain = plain.build([word]);
    const nextThemed = themed.build([word]);
    if (nextPlain !== plainCss && nextThemed === themedCss) {
      missing.push(...[...paths].map((path) => `${path}: ${word}`));
    }
    plainCss = nextPlain;
    themedCss = nextThemed;
  }
  expect(missing.sort()).toEqual([]);
}, 60_000);

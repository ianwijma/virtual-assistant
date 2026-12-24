import { readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { compile } from "tailwindcss";
import { expect, test } from "vitest";

// The theme clears what Tailwind brings, so a class such as `inset-0` makes no
// rule and nothing says so. A word that plain Tailwind builds and the theme
// does not is such a class.
test("every Tailwind class in the tablet's files is in the theme", async () => {
  const stock = readFileSync(
    createRequire(import.meta.url).resolve("tailwindcss/index.css"),
    "utf8",
  );
  const theme = readFileSync(
    new URL(
      "../../../../packages/tokens/generated/tailwind.css",
      import.meta.url,
    ),
    "utf8",
  );
  const folder = new URL("./", import.meta.url);
  const words = new Set<string>();
  for (const name of readdirSync(folder)) {
    if (!name.endsWith(".tsx") || name.endsWith(".test.tsx")) continue;
    const source = readFileSync(new URL(name, folder), "utf8");
    for (const [, , text = ""] of source.matchAll(/(["'`])([^"'`\n]*)\1/g)) {
      // Only words with a dash: prose holds words such as "blur".
      for (const word of text.split(/\s+/)) {
        if (word.includes("-")) words.add(word);
      }
    }
  }

  const plain = await compile(stock);
  const themed = await compile(`${stock}\n${theme}`);
  // build() keeps what it built before: a known word makes the CSS longer.
  let plainCss = plain.build([]);
  let themedCss = themed.build([]);
  const missing: string[] = [];
  for (const word of words) {
    const nextPlain = plain.build([word]);
    const nextThemed = themed.build([word]);
    if (nextPlain !== plainCss && nextThemed === themedCss) missing.push(word);
    plainCss = nextPlain;
    themedCss = nextThemed;
  }
  expect(missing).toEqual([]);
});

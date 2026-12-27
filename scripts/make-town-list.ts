// Makes the list of towns the weather uses: apps/server/src/live_information/towns.tsv.gz.
//
// The source is GeoNames (https://www.geonames.org), under CC BY 4.0: every
// town from 5,000 people. Download it first:
//
//   https://download.geonames.org/export/dump/cities5000.zip
//   bun scripts/make-town-list.ts path/to/cities5000.zip
//
// One town a line, the largest first, with a tab between the fields: GeoNames'
// id, name, other names (with `|` between them), country, region, latitude,
// longitude, population and time zone.

import { gzipSync } from "node:zlib";

const TARGET = new URL(
  "../apps/server/src/live_information/towns.tsv.gz",
  import.meta.url,
).pathname;

/**
 * Names in the Latin alphabet only: speech and the panel give those. One without
 * a capital is another alphabet written out in letters, which nobody types.
 */
const LATIN_NAME =
  /^['’]?[\p{Script=Latin}\p{M}'’. -]*\p{Lu}[\p{Script=Latin}\p{M}'’. -]*$/u;
/** A code of an airport, such as "UTC", and not a name. */
const CODE = /^[A-Z]{2,4}$/;

const source = process.argv[2];
if (!source) {
  console.error("Give the path of cities5000.zip.");
  process.exit(1);
}

const unzipped = Bun.spawnSync(["unzip", "-p", source, "cities5000.txt"]);
if (!unzipped.success) {
  console.error("The file cannot be read.");
  process.exit(1);
}

const towns = unzipped.stdout
  .toString()
  .split("\n")
  .filter((line) => line !== "")
  .map((line) => {
    const fields = line.split("\t");
    const at = (position: number) => fields[position] ?? "";
    const name = at(1);
    const otherNames = new Map<string, string>();
    for (const other of [at(2), ...at(3).split(",")]) {
      const key = other.toLowerCase();
      if (key === name.toLowerCase() || other.length < 2) continue;
      if (!LATIN_NAME.test(other) || CODE.test(other)) continue;
      otherNames.set(key, other);
    }
    // A region is a number in most countries. Only one in letters says something.
    const region = /^[A-Z]{2,3}$/.test(at(10)) ? at(10) : "";
    return {
      population: Number(at(14)),
      line: [
        at(0),
        name,
        [...otherNames.values()].join("|"),
        at(8),
        region,
        // Two decimals, about a kilometre: no more ever leaves the house.
        Number(at(4)).toFixed(2),
        Number(at(5)).toFixed(2),
        at(14),
        at(17),
      ].join("\t"),
    };
  })
  .sort((one, other) => other.population - one.population);

const packed = gzipSync(towns.map((town) => town.line).join("\n"), {
  level: 9,
});
await Bun.write(TARGET, packed);
console.log(`${towns.length} towns, ${packed.length} bytes`);

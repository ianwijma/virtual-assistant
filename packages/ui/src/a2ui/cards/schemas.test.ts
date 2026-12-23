import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import basic from "../../../../../apps/server/src/a2ui/catalogue/basic.json";
import cards from "../../../../../apps/server/src/a2ui/catalogue/cards.json";
import { catalogueFiles } from "./schemas";

const folder = "../../../../../apps/server/src/a2ui/catalogue/";

// Compared as text, not as objects: the order of the properties is the order
// of the arguments in Express.
describe("the catalogue files", () => {
  it.each(["basic.json", "cards.json"] as const)("%s is current", (name) => {
    const written = readFileSync(`${import.meta.dirname}/${folder}${name}`, {
      encoding: "utf8",
    });
    expect(written).toBe(catalogueFiles()[name]);
  });

  it("put required arguments first", () => {
    expect(
      Object.keys(basic.functions.pluralize.properties.args.properties),
    ).toEqual(["value", "other", "zero", "one", "two", "few", "many"]);
  });

  it("define no name twice", () => {
    for (const name of Object.keys(cards.components)) {
      expect(basic.components).not.toHaveProperty(name);
    }
  });
});

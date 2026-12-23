import { describe, expect, it } from "vitest";
import basic from "../../../../../apps/server/src/a2ui/catalogue/basic.json";
import cards from "../../../../../apps/server/src/a2ui/catalogue/cards.json";
import { catalogueFiles } from "./schemas";

// Compared as text, not as objects: the order of the properties is the order
// of the arguments in Express.
describe("the catalogue files", () => {
  it.each([
    ["basic.json", basic],
    ["cards.json", cards],
  ] as const)("%s is current", (name, written) => {
    expect(JSON.stringify(written)).toBe(
      JSON.stringify(JSON.parse(catalogueFiles()[name])),
    );
  });

  it("define no name twice", () => {
    for (const name of Object.keys(cards.components)) {
      expect(basic.components).not.toHaveProperty(name);
    }
  });
});

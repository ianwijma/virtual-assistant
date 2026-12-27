import { expect, test } from "vitest";
import axolotl from "../../../../../figures/axolotl/figure.toml?raw";
import bee from "../../../../../figures/bee/figure.toml?raw";
import butterfly from "../../../../../figures/butterfly/figure.toml?raw";
import { chosenLook, figureLook } from "./figures";

/** The names and labels of the choices of one option, in the manifest's order. */
function choicesOf(manifest: string, option: string) {
  const start = manifest.indexOf(`[[option]]\nname = "${option}"`);
  expect(start).toBeGreaterThan(-1);
  const next = manifest.indexOf("[[option]]", start + 1);
  const section = manifest.slice(start, next < 0 ? undefined : next);
  const choice = /\[\[option\.choice\]\]\nname = "(.+)"\nlabel = "(.+)"/g;
  return [...section.matchAll(choice)].map(([, value, label]) => ({
    value,
    label,
  }));
}

test("the panel offers the looks the figures have", () => {
  for (const [figure, manifest] of Object.entries({
    axolotl,
    bee,
    butterfly,
  })) {
    const look = figureLook(figure);
    if (!look) throw new Error(`${figure} has no look`);
    expect(choicesOf(manifest, look.option)).toEqual(look.choices);
  }
});

test("a colour that no longer exists shows the figure's own", () => {
  const look = figureLook("axolotl");
  if (!look) throw new Error("the axolotl has no look");
  expect(chosenLook(look, { colour: "gold" })).toBe("gold");
  expect(chosenLook(look, { colour: "tartan" })).toBe("pink");
  expect(chosenLook(look, {})).toBe("pink");
});

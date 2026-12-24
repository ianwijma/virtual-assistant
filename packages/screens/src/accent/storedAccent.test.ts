import { expect, it } from "vitest";
import {
  accentFromWire,
  accentToWire,
  isReadableAccent,
  isSameAccent,
  ownColoursAfter,
  type StoredAccent,
} from "./storedAccent";

const own = (first: string): StoredAccent => ({
  name: "own",
  colours: {
    first: { light: first, dark: first },
    second: { light: "#f2c14e", dark: "#f0c987" },
  },
});

it("takes an accent to the wire and back", () => {
  for (const accent of [{ name: "moss" }, own("#0f7b8a")])
    expect(accentFromWire(accentToWire(accent))).toEqual(accent);
  expect(accentToWire(undefined)).toBeNull();
  expect(accentFromWire(null)).toBeUndefined();
});

it("compares accents by value", () => {
  expect(isSameAccent(own("#0f7b8a"), own("#0f7b8a"))).toBe(true);
  expect(isSameAccent(own("#0f7b8a"), own("#e0457b"))).toBe(false);
  expect(isSameAccent({ name: "moss" }, undefined)).toBe(false);
});

it("says when white or near-black text on the first colour is readable", () => {
  expect(isReadableAccent({ name: "tide" })).toBe(true);
  expect(isReadableAccent(own("#0F7B8A"))).toBe(true);
  expect(isReadableAccent(own("#E0457B"))).toBe(true);
  // Neither reaches 4.5 to 1 here.
  expect(isReadableAccent(own("#D1495B"))).toBe(false);
});

it("keeps the stored colour of a wheel handle that did not move", () => {
  const current = {
    first: { light: "#111111", dark: "#222222" },
    second: { light: "#333333", dark: "#444444" },
  };
  const moved = ownColoursAfter(current, [10, 70], [10, 80]);
  expect(moved.first).toBe(current.first);
  expect(moved.second).not.toEqual(current.second);
});

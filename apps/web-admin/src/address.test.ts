import { expect, test } from "vitest";
import { pagePart, pathOf, placeAt } from "./address";

test("an address and its place are each other's", () => {
  for (const [path, place] of [
    ["/people", { page: "people" }],
    ["/devices/d-1", { page: "devices", item: "d-1" }],
    ["/feedback/a%2Fb", { page: "feedback", item: "a/b" }],
  ] as const) {
    expect(placeAt(path)).toEqual(place);
    expect(pathOf(place)).toBe(path);
  }
  expect(pathOf({ page: pagePart("AI tools") })).toBe("/ai-tools");
});

test("the server's own address and a broken one name no place", () => {
  expect(placeAt("/")).toBeUndefined();
  expect(placeAt("/%zz")).toBeUndefined();
});

test("a place never leads to another server", () => {
  const place = placeAt("//evil.example/x");
  expect(place && pathOf(place)).toBe("/evil.example/x");
});

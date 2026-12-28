// @vitest-environment jsdom

import { expect, test } from "vitest";
import routes from "../../server/src/bootstrap/routes.rs?raw";
import { MENU_PAGE, pagePart, pathOf, placeAt } from "./address";
import { DESTINATIONS } from "./frame/Frame";
import { MEMBER_DESTINATIONS } from "./pages/member/destinations";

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

test("the server answers every page's address with the panel, and no other", () => {
  const list = routes.slice(routes.indexOf("PANEL_PAGES: [&str"));
  const served = [
    ...list.slice(0, list.indexOf("];")).matchAll(/^ {4}"(.+)",$/gm),
  ].map(([, page]) => page);
  const pages = [...DESTINATIONS, ...MEMBER_DESTINATIONS].map((one) =>
    pagePart(one.name),
  );
  expect(served.sort()).toEqual([...new Set([...pages, MENU_PAGE])].sort());
});

test("a place never leads to another server", () => {
  const place = placeAt("//evil.example/x");
  expect(place && pathOf(place)).toBe("/evil.example/x");
});

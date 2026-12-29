// @vitest-environment jsdom

import { expect, test } from "vitest";
import { takeOpenedLink } from "./openedLink";

test("the link is read once, and its page takes the place of the token", () => {
  history.replaceState(null, "", "/#admin_link=abc&page=feedback%2Fr-1");
  expect(takeOpenedLink()).toEqual({
    adminLink: "abc",
    askedPath: "/feedback/r-1",
  });
  expect(window.location.href).not.toContain("abc");
  expect(window.location.pathname).toBe("/feedback/r-1");
  expect(window.location.hash).toBe("");
  expect(takeOpenedLink()).toBeUndefined();
});

test("a link without a page leaves the rest of the address", () => {
  history.replaceState(null, "", "/devices?a=1#admin_link=abc");
  expect(takeOpenedLink()).toEqual({
    adminLink: "abc",
    askedPath: "/devices",
  });
  expect(window.location.pathname + window.location.search).toBe(
    "/devices?a=1",
  );
});

test("a page never leads to another server", () => {
  history.replaceState(null, "", "/#page=%2F%2Fevil.example%2Fx");
  const { origin } = window.location;
  takeOpenedLink();
  expect(window.location.href).toBe(`${origin}/evil.example/x`);
});

test("a token before the # is not taken, and another # stays", () => {
  history.replaceState(null, "", "/?admin_link=abc#top");
  expect(takeOpenedLink()).toBeUndefined();
  expect(window.location.hash).toBe("#top");
});

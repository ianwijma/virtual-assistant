// @vitest-environment jsdom

import { expect, test } from "vitest";
import { takeOpenedLink } from "./openedLink";

test("the link is read once and is gone from the address", () => {
  history.replaceState(
    null,
    "",
    "/?a=1#admin_link=abc&page=features%2Ffeedback",
  );
  expect(takeOpenedLink()).toEqual({
    adminLink: "abc",
    page: "features/feedback",
  });
  expect(window.location.href).not.toContain("abc");
  expect(window.location.search).toBe("?a=1");
  expect(takeOpenedLink()).toEqual({});
});

test("a token before the # is not taken, and another # stays", () => {
  history.replaceState(null, "", "/?admin_link=abc#top");
  expect(takeOpenedLink()).toEqual({});
  expect(window.location.hash).toBe("#top");
});

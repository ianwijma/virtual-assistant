// @vitest-environment jsdom

import { beforeEach, expect, test, vi } from "vitest";
import { followKeyboard } from "./followKeyboard";

const root = document.documentElement;
const screenHeight = () => root.style.getPropertyValue("--screen-h");

/** Safari's view of the page: `height` is what the keyboard leaves. */
const view = Object.assign(new EventTarget(), {
  height: 800,
  scale: 1,
  offsetTop: 0,
});
const show = (height: number, scale = 1, offsetTop = 0) => {
  Object.assign(view, { height, scale, offsetTop });
  view.dispatchEvent(new Event("resize"));
};

vi.stubGlobal("visualViewport", view);
Object.defineProperty(root, "clientHeight", { value: 800 });
const scrolledTo = vi.fn();
Element.prototype.scrollIntoView = scrolledTo;
followKeyboard();

beforeEach(() => {
  document.body.innerHTML = "<input />";
  document.querySelector("input")?.focus();
  show(800);
  scrolledTo.mockClear();
});

test("the panel is as high as what the keyboard leaves", () => {
  show(450, 1, 90);
  expect(screenHeight()).toBe("450px");
  expect(root.style.getPropertyValue("--screen-top")).toBe("90px");
  expect(scrolledTo).toHaveBeenCalledOnce();

  show(800);
  expect(screenHeight()).toBe("");
});

test("zooming in is not a keyboard", () => {
  show(400, 2);
  expect(screenHeight()).toBe("");
});

test("without a field there is no keyboard", () => {
  document.querySelector("input")?.blur();
  show(450);
  expect(screenHeight()).toBe("");
});

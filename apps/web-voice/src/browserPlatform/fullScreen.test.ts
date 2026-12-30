// @vitest-environment jsdom

import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createFullScreen } from "./fullScreen";

/** The full screen of this browser, which jsdom has none of. */
const browser = {
  isFull: false,
  isAllowed: true,
  isInstalled: false,
  asked: 0,
};
const own = (target: object, name: string, value: PropertyDescriptor) =>
  Object.defineProperty(target, name, { configurable: true, ...value });

beforeEach(() => {
  Object.assign(browser, {
    isFull: false,
    isAllowed: true,
    isInstalled: false,
    asked: 0,
  });
  own(document, "fullscreenEnabled", { value: true });
  own(document, "fullscreenElement", {
    get: () => (browser.isFull ? document.documentElement : null),
  });
  own(document, "exitFullscreen", {
    value: async () => {
      browser.isFull = false;
    },
  });
  own(document.documentElement, "requestFullscreen", {
    value: async () => {
      browser.asked++;
      if (!browser.isAllowed) throw new TypeError("no touch");
      browser.isFull = true;
    },
  });
  own(window, "matchMedia", {
    value: () => ({ matches: browser.isInstalled }),
  });
});
afterEach(() => localStorage.clear());

const touch = async () => {
  fireEvent.click(document.body);
  await vi.waitFor(() => {});
};

test("it is off at first, and the switch acts at the touch on it", async () => {
  const fullScreen = createFullScreen(document);
  const stop = fullScreen.followFirstTouch();
  expect(fullScreen.isOn()).toBe(false);
  await touch();
  expect(browser.asked).toBe(0);
  fullScreen.choose(true);
  await touch();
  expect(fullScreen.isOn()).toBe(true);
  expect(browser.isFull).toBe(true);
  fullScreen.choose(false);
  await touch();
  expect(browser.isFull).toBe(false);

  // Off again before the browser has answered.
  fullScreen.choose(true);
  fullScreen.choose(false);
  await touch();
  expect(browser.isFull).toBe(false);
  stop();
});

test("once for each load: after Esc it stays away until the next page", async () => {
  createFullScreen(document).choose(true);
  await touch();
  browser.isFull = false;
  browser.asked = 0;

  const loaded = createFullScreen(document);
  const stop = loaded.followFirstTouch();
  // Without a touch it asks for nothing.
  expect(browser.asked).toBe(0);
  browser.isAllowed = false;
  await touch();
  expect(browser.isFull).toBe(false);
  browser.isAllowed = true;
  await touch();
  expect(browser.isFull).toBe(true);

  browser.isFull = false;
  await touch();
  expect(browser.isFull).toBe(false);
  expect(loaded.isOn()).toBe(true);
  stop();

  // Another tab had the web app meanwhile, and "Use here" shows it again.
  const stopAgain = loaded.followFirstTouch();
  await touch();
  expect(browser.isFull).toBe(false);
  stopAgain();
});

test("there is no switch where it cannot be done, or where no bars are", () => {
  const fullScreen = createFullScreen(document);
  browser.isInstalled = true;
  expect(fullScreen.isOn()).toBeUndefined();
  browser.isInstalled = false;
  own(document, "fullscreenEnabled", { value: false });
  expect(fullScreen.isOn()).toBeUndefined();
});

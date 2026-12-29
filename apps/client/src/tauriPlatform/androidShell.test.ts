// @vitest-environment jsdom

import { afterEach, expect, it, vi } from "vitest";
import {
  androidComfort,
  currentLux,
  watchTappedNotification,
} from "./androidShell";

afterEach(() => {
  window.HeemTapped = undefined;
  window.HeemLight = undefined;
  window.HeemComfort = undefined;
});

/** The shell: a touch on a notification, taken once. */
function touch(id: string) {
  let left = id;
  window.HeemTapped = {
    take() {
      const taken = left;
      left = "";
      return taken;
    },
  };
}

it("tells of the touch that started the app, and of each later one, once", () => {
  const onTap = vi.fn();
  touch("n1");
  const stop = watchTappedNotification(onTap);
  window.dispatchEvent(new Event("heem-notification-tapped"));
  expect(onTap.mock.calls).toEqual([["n1"]]);
  touch("n2");
  window.dispatchEvent(new Event("heem-notification-tapped"));
  expect(onTap.mock.calls).toEqual([["n1"], ["n2"]]);
  stop();
  touch("n3");
  window.dispatchEvent(new Event("heem-notification-tapped"));
  expect(onTap).toHaveBeenCalledTimes(2);
});

it("the light and the comfort are the shell's, and nothing without it", () => {
  expect(currentLux()).toBeUndefined();
  androidComfort.setBrightnessPercent(10);
  androidComfort.setVolumePercent(10);

  const setBrightnessPercent = vi.fn();
  const setVolumePercent = vi.fn();
  window.HeemLight = { currentLux: () => 7 };
  window.HeemComfort = { setBrightnessPercent, setVolumePercent };
  expect(currentLux()).toBe(7);
  androidComfort.setBrightnessPercent(20);
  androidComfort.setVolumePercent(30);
  expect(setBrightnessPercent.mock.calls).toEqual([[20]]);
  expect(setVolumePercent.mock.calls).toEqual([[30]]);
});

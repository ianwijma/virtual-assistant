// @vitest-environment jsdom

import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ASK_AGAIN_MS, createScreenLock } from "./screenLock";

/** One lock that the browser gave. */
class GivenLock extends EventTarget {
  released = false;
  async release() {
    if (this.released) return;
    this.released = true;
    this.dispatchEvent(new Event("release"));
  }
}

/** A browser that answers when the test says so. */
function fakeBrowser() {
  const given: GivenLock[] = [];
  const waiting: {
    resolve: (lock: GivenLock) => void;
    reject: (why: unknown) => void;
  }[] = [];
  const request = vi.fn(
    () =>
      new Promise<GivenLock>((resolve, reject) => {
        waiting.push({ resolve, reject });
      }),
  );
  const settle = () => vi.advanceTimersByTimeAsync(0);
  return {
    wakeLock: { request } as unknown as WakeLock,
    request,
    given,
    async allow() {
      const lock = new GivenLock();
      given.push(lock);
      waiting.shift()?.resolve(lock);
      await settle();
    },
    async refuse() {
      waiting.shift()?.reject(new DOMException("", "NotAllowedError"));
      await settle();
    },
  };
}

const see = (state: DocumentVisibilityState) => {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(state);
  document.dispatchEvent(new Event("visibilitychange"));
};

beforeEach(() => {
  vi.useFakeTimers();
  see("visible");
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("the screen is asked for again after the page was hidden, and after the browser let go", async () => {
  const browser = fakeBrowser();
  const lock = createScreenLock(document, browser.wakeLock);
  const told = vi.fn();
  lock.subscribe(told);
  await browser.allow();
  expect(lock.state()).toBe("held");
  expect(told).toHaveBeenCalledOnce();

  see("hidden");
  expect(browser.given[0]?.released).toBe(true);
  await vi.advanceTimersByTimeAsync(ASK_AGAIN_MS);
  expect(browser.request).toHaveBeenCalledTimes(1);
  see("visible");
  expect(browser.request).toHaveBeenCalledTimes(2);
  await browser.allow();
  expect(lock.state()).toBe("held");

  await browser.given[1]?.release();
  expect(lock.state()).toBeUndefined();
  await vi.advanceTimersByTimeAsync(ASK_AGAIN_MS);
  expect(browser.request).toHaveBeenCalledTimes(3);
  await browser.refuse();
  expect(lock.state()).toBe("refused");
  lock.close();
});

test("an answer that comes after the page was hidden or removed is given back", async () => {
  const browser = fakeBrowser();
  const lock = createScreenLock(document, browser.wakeLock);
  see("hidden");
  see("visible");
  await browser.allow();
  expect(browser.given[0]?.released).toBe(true);
  expect(lock.state()).toBeUndefined();
  lock.close();
  await browser.allow();
  expect(browser.given[1]?.released).toBe(true);
  see("hidden");
  see("visible");
  expect(browser.request).toHaveBeenCalledTimes(2);

  expect(createScreenLock(document, undefined).state()).toBe("unsupported");
});

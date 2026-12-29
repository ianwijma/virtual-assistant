// @vitest-environment jsdom

import { createBridge } from "@heem/bridge";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { App, START_WAIT_MS } from "./App";

afterEach(cleanup);

const envelope = (type: string, body: unknown) =>
  JSON.stringify({ type, id: 1, body });
const welcome = envelope("session.welcome", { household_name: "Casa Test" });
const failed = envelope("session.connect_failed", {});

/** A page whose core says `early` before the page listens. */
async function openPage(early: string[] = []) {
  let receive: (text: string) => void = () => {};
  let breakDown = () => {};
  let failToOpen = () => {};
  const reload = vi.fn();
  const bridge = createBridge({
    start: (give) => {
      receive = give;
    },
    post: () => {},
    close: () => {},
  });
  for (const text of early) receive(text);
  const open: Parameters<typeof App>[0]["open"] = async (
    onBroken,
    onOpenFailed,
  ) => {
    breakDown = onBroken;
    failToOpen = () => onOpenFailed({ reason: "no_storage", message: "none" });
    return bridge;
  };
  await act(async () => {
    render(<App open={open} reload={reload} />);
  });
  return {
    reload,
    say: (text: string) => act(() => receive(text)),
    breakDown: () => act(() => breakDown()),
    failToOpen: () => act(() => failToOpen()),
  };
}

const away = () => screen.queryByText(/Home cannot be reached/);

test("the page follows the connection to its server", async () => {
  const { say } = await openPage();
  expect(screen.getByRole("status").textContent).toBe("Connecting…");

  say(welcome);
  expect(screen.getByRole("heading").textContent).toBe("Casa Test");
  expect(screen.getByRole("status").textContent).toBe("Connected.");
  say(failed);
  expect(away()).not.toBeNull();
  say(welcome);
  expect(away()).toBeNull();
});

test("a connection that was mended before the page listened is connected", async () => {
  await openPage([failed, welcome]);
  expect(screen.getByRole("status").textContent).toBe("Connected.");
});

test("a server that stays silent is told after a while, and may still answer", async () => {
  vi.useFakeTimers();
  try {
    const { say, reload } = await openPage();
    act(() => vi.advanceTimersByTime(START_WAIT_MS));
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(reload).toHaveBeenCalledOnce();
    say(welcome);
    expect(away()).toBeNull();
    cleanup();

    await openPage([welcome]);
    act(() => vi.advanceTimersByTime(START_WAIT_MS));
    expect(away()).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});

test("a core that does not run is told, and tried again with a new page", async () => {
  const { breakDown, reload } = await openPage();
  breakDown();
  expect(away()).not.toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(reload).toHaveBeenCalledOnce();

  cleanup();
  const { failToOpen } = await openPage();
  failToOpen();
  expect(away()).not.toBeNull();

  cleanup();
  await act(async () => {
    render(<App open={() => Promise.reject(new Error())} reload={reload} />);
  });
  expect(away()).not.toBeNull();
});

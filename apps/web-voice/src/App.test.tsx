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
import { createTabPlace } from "./tabPlace";

afterEach(cleanup);

// Without Web Locks: the tab has its place at once.
const newPlace = () => createTabPlace(undefined, "place");

const envelope = (type: string, body: unknown) =>
  JSON.stringify({ type, id: 1, body });
const welcome = envelope("session.welcome", { household_name: "Casa Test" });
const failed = envelope("session.connect_failed", {});

/** A page whose core says `early` before the page listens. */
async function openPage(early: string[] = []) {
  let receive: (text: string) => void = () => {};
  let breakDown = () => {};
  let failToOpen = (_reason: "no_storage" | "place_taken") => {};
  const reload = vi.fn();
  const close = vi.fn();
  const bridge = () =>
    createBridge({
      start: (give) => {
        receive = give;
      },
      post: () => {},
      close,
    });
  // The bridge of the next core: made ahead, so that it can already speak.
  let ready: ReturnType<typeof bridge> | undefined = bridge();
  for (const text of early) receive(text);
  const open = vi.fn<Parameters<typeof App>[0]["open"]>(
    async (onBroken, onOpenFailed) => {
      breakDown = onBroken;
      failToOpen = (reason) => onOpenFailed({ reason, message: "none" });
      const made = ready ?? bridge();
      ready = undefined;
      return made;
    },
  );
  await act(async () => {
    render(<App place={newPlace()} open={open} reload={reload} />);
  });
  return {
    reload,
    close,
    open,
    say: (text: string) => act(() => receive(text)),
    breakDown: () => act(() => breakDown()),
    failToOpen: (reason: "no_storage" | "place_taken" = "no_storage") =>
      act(() => failToOpen(reason)),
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
  const { breakDown, reload, say, close } = await openPage();
  breakDown();
  expect(away()).not.toBeNull();
  expect(close).toHaveBeenCalled();
  // A dead bridge takes no sends, so it is not heard any more either.
  say(welcome);
  expect(away()).not.toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(reload).toHaveBeenCalledOnce();

  cleanup();
  const { failToOpen } = await openPage();
  failToOpen();
  expect(away()).not.toBeNull();

  cleanup();
  await act(async () => {
    render(
      <App
        place={newPlace()}
        open={() => Promise.reject(new Error())}
        reload={reload}
      />,
    );
  });
  expect(away()).not.toBeNull();
});

test("a tab whose saved copy was taken stops, until Use here", async () => {
  const { say, close, open } = await openPage([welcome]);
  say(envelope("device_copy.save_failed", { reason: "place_taken" }));
  expect(screen.getByRole("heading").textContent).toBe(
    "Heem is open in another tab",
  );
  expect(close).toHaveBeenCalledOnce();
  expect(open).toHaveBeenCalledOnce();

  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Use here" }));
  });
  expect(open).toHaveBeenCalledTimes(2);
  say(welcome);
  expect(screen.getByRole("status").textContent).toBe("Connected.");
});

test("a core that finds the copy taken as it opens is not broken", async () => {
  const { failToOpen } = await openPage();
  failToOpen("place_taken");
  expect(screen.queryByRole("button", { name: "Use here" })).not.toBeNull();
});

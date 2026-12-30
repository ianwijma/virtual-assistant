// @vitest-environment jsdom

import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import type { CoreEvents } from "./bridge";
import { browserPlatform } from "./browserPlatform";
import { openFakeCore } from "./fakeCore";
import { createTabPlace } from "./tabPlace";

let isWide = true;

beforeEach(() => {
  isWide = true;
  // jsdom has neither; the components ask for them.
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: isWide && query.includes("min-width"),
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});
afterEach(cleanup);

/** Ada's browser, with an address typed in. */
async function openAt(path: string) {
  // As a new page: the entries of the test before are not of this one.
  history.pushState(null, "", path);
  let events: CoreEvents | undefined;
  const loadAnew = vi.fn();
  const open = async (given: CoreEvents) => {
    events = given;
    return openFakeCore("personal", given);
  };
  await act(async () => {
    render(
      <App
        place={createTabPlace(undefined, "place")}
        core={{ open, clearCopy: async () => {}, prepareClearing: () => {} }}
        platform={{ ...browserPlatform, loadAnew }}
      />,
    );
  });
  return { loadAnew, takeOver: () => act(async () => events?.onStartAgain()) };
}

const isAt = (path: string) =>
  waitFor(() => expect(window.location.pathname).toBe(path));
/** The last one is in front: the pages behind stay, and jsdom hides nothing. */
const press = async (name: string) => {
  const found = await screen.findAllByRole("button", { name });
  await act(async () => {
    fireEvent.click(found[found.length - 1]);
  });
};
const go = (steps: number) =>
  act(async () => {
    history.go(steps);
    await new Promise((resolve) => setTimeout(resolve, 50));
  });

test("an address opens its page, and Back goes to the page before", async () => {
  await openAt("/app/timeline");
  await isAt("/app/timeline");
  const entries = history.length;
  await press("Lists");
  await isAt("/app/lists");
  await press("Lists");
  // The first page has two entries.
  expect(history.length).toBe(entries + 2);
  await go(-1);
  await isAt("/app/timeline");
  await go(1);
  await isAt("/app/lists");
  expect(history.length).toBe(entries + 2);
});

test("an address without a page takes that of the screen it opens on", async () => {
  for (const path of ["/app/", "/app/nowhere", "/app/settings/sound"]) {
    const entries = history.length;
    await openAt(path);
    await isAt("/app/overview");
    // Only the entry of the typed address itself.
    expect(history.length).toBe(entries + 1);
    cleanup();
  }
});

test("the way back out of the settings is that of the browser", async () => {
  isWide = false;
  await openAt("/app/timeline");
  await isAt("/app/timeline");
  await act(async () => {
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
  });
  await isAt("/app/settings");
  await press("Look");
  await isAt("/app/settings/look");
  await go(-1);
  await isAt("/app/settings");
  await press("Look");
  await isAt("/app/settings/look");
  const entries = history.length;
  // The link to the list, and then the one out of the settings.
  await press("Settings");
  await isAt("/app/settings");
  await press("Back");
  await isAt("/app/timeline");
  expect(history.length).toBe(entries);
});

test("the way back from the page Listening is that of the browser too", async () => {
  isWide = false;
  const width = window.innerWidth;
  window.innerWidth = 390;
  // Between the group in the list and the link of the hidden page "Your voice".
  const pressBack = () =>
    act(async () => {
      const [, back] = screen.getAllByRole("button", { name: "Voice" });
      if (back) fireEvent.click(back);
    });
  try {
    await openAt("/app/settings/voice");
    await isAt("/app/settings/voice");
    await press("Listening");
    await isAt("/app/settings/voice/listening");
    const entries = history.length;
    await pressBack();
    await isAt("/app/settings/voice");
    expect(history.length).toBe(entries);
    cleanup();

    // Nothing came before it: the group takes its place.
    await openAt("/app/settings/voice/listening");
    await isAt("/app/settings/voice/listening");
    const before = history.length;
    await pressBack();
    await isAt("/app/settings/voice");
    expect(history.length).toBe(before);
  } finally {
    window.innerWidth = width;
  }
});

test("Back asks first when something is not saved, and Stay keeps the address", async () => {
  await openAt("/app/timeline");
  await isAt("/app/timeline");
  await press("Settings");
  await isAt("/app/settings");
  const toggle = await screen.findByRole("switch", { name: "Reduced motion" });
  await act(async () => {
    fireEvent.click(toggle);
  });
  await go(-1);
  await press("Stay");
  await isAt("/app/settings");
  expect(toggle.getAttribute("aria-checked")).toBe("true");
  await go(-1);
  await press("Discard");
  await isAt("/app/timeline");
});

test("Back closes an open sheet first, and the next one goes to the page before", async () => {
  isWide = false;
  const width = window.innerWidth;
  window.innerWidth = 390;
  try {
    await openAt("/app/timeline");
    await isAt("/app/timeline");
    await press("Overview");
    await isAt("/app/overview");
    await press("All");
    expect(screen.queryByText("All areas")).toBeTruthy();
    await go(-1);
    await waitFor(() => expect(screen.queryByText("All areas")).toBeNull());
    await isAt("/app/overview");
    await go(-1);
    await isAt("/app/timeline");
  } finally {
    window.innerWidth = width;
  }
});

test("who stays after Escape is asked again by Back", async () => {
  await openAt("/app/timeline");
  await isAt("/app/timeline");
  await press("Settings");
  await isAt("/app/settings");
  const toggle = await screen.findByRole("switch", { name: "Reduced motion" });
  await act(async () => {
    fireEvent.click(toggle);
  });
  await act(async () => {
    fireEvent.keyDown(window, { key: "Escape" });
  });
  await press("Stay");
  await go(-1);
  await press("Stay");
  await isAt("/app/settings");
  expect(toggle.getAttribute("aria-checked")).toBe("true");
});

test("one Back leaves a first page, and with nothing before it Forward is kept", async () => {
  await openAt("/app/timeline");
  await isAt("/app/timeline");
  await press("Lists");
  await isAt("/app/lists");
  await go(-1);
  await isAt("/app/timeline");
  // As in a tab with nothing before Heem.
  const back = vi.spyOn(history, "back").mockImplementation(() => {});
  await go(-1);
  expect(back).toHaveBeenCalledOnce();
  back.mockRestore();
  await act(async () => {
    fireEvent.pointerDown(document.body);
    await new Promise((resolve) => setTimeout(resolve, 50));
  });
  await go(1);
  await isAt("/app/lists");
});

test("the settings as the first page have the screen behind them after them", async () => {
  isWide = false;
  await openAt("/app/settings");
  await press("Look");
  await isAt("/app/settings/look");
  await press("Settings");
  await isAt("/app/settings");
  await press("Back");
  await isAt("/app/overview");
  await go(-1);
  await isAt("/app/settings");
  await screen.findByRole("button", { name: "Look" });
});

test("Back closes a sheet on the first page too, and Forward is kept", async () => {
  isWide = false;
  const width = window.innerWidth;
  window.innerWidth = 390;
  try {
    await openAt("/app/timeline");
    await isAt("/app/timeline");
    await press("All");
    await go(-1);
    await waitFor(() => expect(screen.queryByText("All areas")).toBeNull());
    await isAt("/app/timeline");
    await press("Overview");
    await isAt("/app/overview");
    await go(-1);
    await isAt("/app/timeline");
    await press("All");
    await press("Close");
    await waitFor(() => expect(screen.queryByText("All areas")).toBeNull());
    await go(1);
    await isAt("/app/overview");
  } finally {
    window.innerWidth = width;
  }
});

test("an open list has its address, and one that is gone gives the lists", async () => {
  await openAt("/app/lists");
  await isAt("/app/lists");
  const shopping = await screen.findAllByRole("button", { name: /^Shopping/ });
  await act(async () => {
    fireEvent.click(shopping[0]);
  });
  await isAt("/app/lists/shopping");
  await go(-1);
  await isAt("/app/lists");
  cleanup();
  await openAt("/app/lists/groceries");
  await isAt("/app/lists");
});

test("the browser asks before it leaves Heem with something that is not saved", async () => {
  const isAskedToStay = () => {
    const event = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(event);
    return event.defaultPrevented;
  };
  const { takeOver } = await openAt("/app/settings");
  const toggle = await screen.findByRole("switch", { name: "Reduced motion" });
  expect(isAskedToStay()).toBe(false);
  await act(async () => {
    fireEvent.click(toggle);
  });
  expect(isAskedToStay()).toBe(true);
  // Nothing holds up the page that begins again for somebody else.
  await takeOver();
  expect(isAskedToStay()).toBe(false);
});

test("a page that begins again for somebody else forgets the address", async () => {
  const { loadAnew, takeOver } = await openAt("/app/lists/shopping");
  await isAt("/app/lists/shopping");
  await takeOver();
  expect(loadAnew).toHaveBeenCalledOnce();
  expect(window.location.pathname).toBe("/app/");
});

// @vitest-environment jsdom

import type { AssistantWindowSettings } from "@heem/app-frame/platform";
import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { OpenRequest } from "./assistantWindow";

type Listener = (body: unknown, envelope: { re?: number }) => void;

/** What the page asked of the desktop, in order, and what the test brings. */
const desktop = vi.hoisted(() => ({
  done: [] as string[],
  closing: "bar" as AssistantWindowSettings["closing"],
  open: (_: OpenRequest) => {},
  close: (_: "page" | "desktop") => {},
  /** Whether the window can show, or when that is known. */
  shows: true as boolean | Promise<boolean>,
  listeners: new Map<string, Set<Listener>>(),
}));

const bridge = vi.hoisted(
  () =>
    ({
      send: (type: string) => {
        if (type === "call.start") desktop.done.push("start");
        return 1;
      },
      request: () => new Promise(() => {}),
      on: (type: string, listener: Listener) => {
        const all = desktop.listeners.get(type) ?? new Set();
        desktop.listeners.set(type, all.add(listener));
        return () => all.delete(listener);
      },
    }) as unknown as Bridge,
);

vi.mock("../bridge", () => ({ openBridge: () => bridge }));
// No event of the desktop comes here but those the test brings.
vi.mock("../tauriPlatform/desktopEvent", () => ({
  onDesktopEvent: () => () => {},
}));
// The figure needs a graphics card and the built figure core.
vi.mock("@heem/app-frame/figure", () => ({ AssistantFigure: () => null }));
vi.mock("../launcher/deviceWiring", async () => {
  const { fakeListeningApi } = await import("@heem/app-frame/settings");
  return {
    wireDevice: () => ({
      deviceOwner: new Promise(() => {}),
      listeningApi: fakeListeningApi(),
    }),
  };
});
vi.mock("./assistantWindow", async (original) => ({
  ...(await original<typeof import("./assistantWindow")>()),
  tauriAssistantWindowApi: () => ({
    read: async () => ({
      closing: desktop.closing,
      wordsInBar: false,
      barOnTop: true,
      smallOnTop: false,
      largeOnTop: false,
      startsAtLogin: true,
    }),
    save: async () => {},
    onChange: (_: unknown, onSubscribed?: () => void) => {
      onSubscribed?.();
      return () => {};
    },
  }),
  onOpenRequest: (open: typeof desktop.open) => {
    desktop.open = open;
    return () => {};
  },
  onCloseRequest: (close: typeof desktop.close) => {
    desktop.close = close;
    return () => {};
  },
  showWindow: async (size: string) => {
    desktop.done.push(`show ${size}`);
    return desktop.shows;
  },
  hideWindow: () => desktop.done.push("hide"),
  arrangeWindow: () => {},
  mainWindowIsOpen: async () => false,
  endConversation: async () => {
    desktop.done.push("end");
  },
}));

const bring = (type: string, body: unknown, envelope: { re?: number } = {}) =>
  act(() => {
    for (const listener of [...(desktop.listeners.get(type) ?? [])])
      listener(body, envelope);
  });

beforeEach(() => {
  desktop.done.length = 0;
  desktop.closing = "bar";
  desktop.shows = true;
  desktop.listeners.clear();
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  // The page is in the app: it opens and hides a real window.
  Object.assign(window, { __TAURI_INTERNALS__: {} });
  vi.resetModules();
});
afterEach(() => {
  cleanup();
  Reflect.deleteProperty(window, "__TAURI_INTERNALS__");
});

const assigned = (...names: string[]) => ({
  assistants: names.map((name) => ({
    assistant: name.toLowerCase(),
    name,
    wake_phrases: [],
  })),
});

/** A request to open, asked so many milliseconds ago. */
const asked = (
  size: OpenRequest["size"],
  start = false,
  ago = 0,
): OpenRequest => {
  const askedAt = Date.now() - ago;
  return { size, askedAt, startAskedAt: start ? askedAt : null };
};

/** The page of a signed-in person, with the window closed. */
async function startPage() {
  const { AssistantRoot } = await import("./AssistantRoot");
  const { PlatformProvider } = await import("@heem/app-frame/platform");
  const { platform } = await import("../tauriPlatform");
  render(
    <ReducedMotionProvider reduced>
      <PlatformProvider platform={platform}>
        <AssistantRoot />
      </PlatformProvider>
    </ReducedMotionProvider>,
  );
  await act(async () => {});
  bring("session.welcome", { device: "d1", person: "ada" });
  bring("assistants.assigned", assigned("Juno"));
}

/** The window of a signed-in person, open in this size. */
async function openWindow(size: OpenRequest["size"]) {
  await startPage();
  await act(async () => desktop.open(asked(size)));
}

const states = async (...all: string[]) => {
  for (const state of all) {
    bring("voice.state", { state });
    await act(async () => {});
  }
};

test("with the window closed, the bar shows while the assistant hears and answers", async () => {
  await startPage();
  // A typed question, or a reminder that is spoken: nobody was heard.
  await states("thinking", "speaking", "idle");
  expect(desktop.done).toEqual([]);

  await states("listening", "thinking", "speaking");
  expect(desktop.done).toEqual(["show bar"]);
  // The pause before a second try is not the end of it.
  await states("idle", "follow_up");
  await new Promise((done) => setTimeout(done, 900));
  expect(desktop.done).toEqual(["show bar"]);

  // It stops listening: the bar goes, also while the conversation is still
  // open for the next wake word.
  bring("voice.text", { line: 1, from: "heard", append: "Hi", done: true });
  await states("idle");
  await waitFor(() => expect(desktop.done).toEqual(["show bar", "hide"]));
});

test("closed to keep talking, no bar comes until the next conversation", async () => {
  desktop.closing = "goes_on";
  await openWindow("small");
  await states("listening");
  await act(async () => desktop.close("page"));
  await states("thinking", "speaking", "idle", "follow_up");
  expect(desktop.done).toEqual(["show small", "hide"]);

  // The next one begins at once.
  bring("voice.closed", {});
  await states("listening");
  expect(desktop.done).toEqual(["show small", "hide", "show bar"]);
});

test("a conversation starts once the window shows, unless nobody wants it any more", async () => {
  await openWindow("small");
  desktop.done.length = 0;

  // Too long after the click.
  await act(async () => desktop.open(asked("small", true, 16_000)));
  expect(desktop.done).toEqual(["show small"]);

  // The computer is locked: nothing shows, and nothing starts later either.
  desktop.shows = false;
  await act(async () => desktop.open(asked("small", true)));
  desktop.shows = true;
  await act(async () => desktop.open(asked("small")));
  expect(desktop.done).not.toContain("start");

  // Closed before it shows.
  let itShows = (_: boolean) => {};
  desktop.shows = new Promise((done) => {
    itShows = done;
  });
  await act(async () => desktop.open(asked("small", true)));
  await act(async () => desktop.close("page"));
  await act(async () => itShows(true));
  expect(desktop.done).not.toContain("start");

  desktop.shows = true;
  desktop.done.length = 0;
  await act(async () => desktop.open(asked("small", true)));
  expect(desktop.done).toEqual(["show small", "start"]);
});

test("with only the wake word said, closing ends the listening before it hides", async () => {
  desktop.closing = "ends";
  await openWindow("small");
  // The server listens, and no words were recognised yet.
  bring("voice.state", { state: "listening" });
  expect(screen.getByRole("button", { name: "End" })).toBeTruthy();
  await act(async () => desktop.close("page"));
  await waitFor(() =>
    expect(desktop.done).toEqual(["show small", "end", "hide"]),
  );
});

test("Alt and F4 waits for the question about words that are not saved", async () => {
  await openWindow("large");
  // The modules are fresh for each test: the sheet has to be of the same
  // package as the window's, which knows its own open sheets.
  const { ReducedMotionProvider, Sheet, SheetLayer } = await import("@heem/ui");
  function Note() {
    const [open, setOpen] = useState(true);
    const close = () => setOpen(false);
    return (
      <ReducedMotionProvider reduced>
        <SheetLayer open={open} onDismiss={close}>
          <Sheet title="Plans" onClose={close} unsaved={["Text"]} />
        </SheetLayer>
      </ReducedMotionProvider>
    );
  }
  render(<Note />);
  await act(async () => desktop.close("page"));
  expect(desktop.done).toEqual(["show large"]);
  fireEvent.click(screen.getByRole("button", { name: "Stay" }));
  expect(desktop.done).toEqual(["show large"]);
  await act(async () => desktop.close("page"));
  fireEvent.click(screen.getByRole("button", { name: "Discard" }));
  await waitFor(() => expect(desktop.done).toEqual(["show large", "hide"]));
});

test("with only the wake word said, closing shows the bar until it is over", async () => {
  await openWindow("small");
  bring("voice.state", { state: "listening" });
  await act(async () => desktop.close("page"));
  expect(desktop.done).toEqual(["show small", "show bar"]);
  bring("voice.closed", {});
  await waitFor(() =>
    expect(desktop.done).toEqual(["show small", "show bar", "hide"]),
  );
});

test.each([
  [
    "the server no longer knows the device",
    {
      version: { major: 1, minor: 0 },
      server_version: "1",
      household_name: "Home",
    },
  ],
  ["another person is signed in", { device: "d1", person: "bob" }],
])(
  "when %s, the window hides and nothing of the person stays",
  async (_, welcome) => {
    await openWindow("large");
    bring("voice.text", {
      line: 1,
      from: "assistant",
      append: "Your secret",
      done: true,
      assistant: "juno",
    });
    const draftOf = () =>
      screen.getByPlaceholderText<HTMLTextAreaElement>("Message Juno");
    fireEvent.change(draftOf(), { target: { value: "My words" } });
    expect(screen.getByText("Your secret")).toBeTruthy();

    bring("session.welcome", welcome);
    await act(async () => {});
    expect(desktop.done).toContain("hide");
    expect(screen.queryByText("Your secret")).toBeNull();

    // Whoever opens it next finds it empty.
    bring("session.welcome", { device: "d1", person: "bob" });
    bring("assistants.assigned", assigned("Juno"));
    await act(async () => desktop.open(asked("large")));
    expect(screen.queryByText("Your secret")).toBeNull();
    expect(draftOf().value).toBe("");
  },
);

test("a click on the button starts a conversation", async () => {
  await openWindow("small");
  bring("session.welcome", { device: "d1", person: "ada" });
  bring("assistants.assigned", assigned("Juno"));
  desktop.done.length = 0;
  fireEvent.click(screen.getByRole("button", { name: "Start a conversation" }));
  expect(desktop.done).toContain("start");
});

test("without an assistant nothing can be started", async () => {
  await openWindow("small");
  bring("assistants.assigned", assigned());
  expect(screen.queryByText("Juno")).toBeNull();
  const start = screen.getByRole<HTMLButtonElement>("button", {
    name: "Start a conversation",
  });
  expect(start.disabled).toBe(true);
});

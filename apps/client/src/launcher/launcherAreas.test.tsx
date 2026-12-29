// @vitest-environment jsdom

import type { AreaRequest } from "@heem/app-frame/screens";
import { ReducedMotionProvider, Sheet, SheetLayer } from "@heem/ui";
import { act, useState } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeAll, beforeEach, expect, test } from "vitest";
import { LauncherView, type LauncherViewProps } from "./LauncherView";
import type { LauncherLayout } from "./layoutSizes";
import { sampleCore } from "./preview/sampleCore";

beforeAll(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  Element.prototype.scrollIntoView = () => {};
});

const nothing = () => {};
const usage = { scores: async () => new Map(), used: async () => {} };
let page: HTMLElement;
let root: ReturnType<typeof createRoot>;
let layout: LauncherLayout;
/** The areas that were drawn, the last one last. */
let asked: { request: AreaRequest; shown: boolean }[];
/** Whether a sheet is open in the area. */
let sheetOpen: boolean;
let closed: number;
const listeners = new Map<string, Set<(body: unknown) => void>>();
/** The sample core, that also says what a test makes it say. */
const core = {
  ...sampleCore,
  on: (type: string, listener: (body: unknown) => void) => {
    const all = listeners.get(type) ?? new Set();
    listeners.set(type, all.add(listener));
    const stop = sampleCore.on(type as "session.welcome", listener);
    return () => {
      stop();
      all.delete(listener);
    };
  },
} as typeof sampleCore;

function Area() {
  const [open, setOpen] = useState(sheetOpen);
  return (
    <>
      <textarea aria-label="In the area" />
      <SheetLayer open={open} onDismiss={() => setOpen(false)}>
        <Sheet title="A sheet" onClose={() => setOpen(false)} />
      </SheetLayer>
    </>
  );
}

const show = (more: Partial<LauncherViewProps> = {}) =>
  act(async () =>
    root.render(
      <ReducedMotionProvider reduced>
        <LauncherView
          bridge={core}
          usage={usage}
          active
          assistantName="Juno"
          personId="p1"
          personName="Robin"
          renderArea={(request, shown) => {
            asked.push({ request, shown });
            return <Area />;
          }}
          onOpenAssistant={nothing}
          onOpenSettings={nothing}
          onClose={() => {
            closed += 1;
          }}
          onLayoutChange={(next) => {
            layout = next;
          }}
          {...more}
        />
      </ReducedMotionProvider>,
    ),
  );

beforeEach(async () => {
  asked = [];
  sheetOpen = false;
  closed = 0;
  listeners.clear();
  page = document.body.appendChild(document.createElement("div"));
  root = createRoot(page);
  await show();
});
afterEach(async () => {
  await act(async () => root.unmount());
  page.remove();
});

const line = () => {
  const found = page.querySelector<HTMLInputElement>(
    "[data-launcher-head] input",
  );
  if (!found) throw new Error("no search line");
  return found;
};
const press = async (words: string) => {
  // The row, not the chip above it.
  const found = [...page.querySelectorAll<HTMLElement>("*")]
    .filter(
      (element) =>
        element.children.length === 0 && element.textContent === words,
    )
    .at(-1);
  if (!found) throw new Error(`no "${words}"`);
  await act(async () => found.click());
};
const key = (name: string, ctrlKey = false) =>
  act(async () => {
    line().dispatchEvent(
      new KeyboardEvent("keydown", {
        key: name,
        ctrlKey,
        bubbles: true,
        cancelable: true,
      }),
    );
  });
const type = (words: string) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )?.set?.call(line(), words);
    line().dispatchEvent(new Event("input", { bubbles: true }));
  });

test("Lists shows every list, Enter opens one, and Back goes the same way", async () => {
  await press("Lists");
  expect(page.textContent).toContain("Hardware store");
  expect(layout).toBe("list");
  await press("Hardware store");
  expect(asked.at(-1)).toMatchObject({
    request: { key: "list:h" },
    shown: true,
  });
  expect(layout).toBe("area");
  await key("Escape");
  expect(page.textContent).toContain("Hardware store");
  expect(asked.at(-1)?.shown).toBe(false);
  await key("Escape");
  expect(page.textContent).toContain("Clipboard");
});

test("a chat is opened from the list, and Ctrl N starts a new one", async () => {
  await press("Chats");
  await press("What is on for tomorrow?");
  expect(asked.at(-1)?.request).toMatchObject({
    key: "chat",
    conversation: { conversationId: "k1", assistantId: "juno" },
  });
  await key("Escape");
  await key("n", true);
  expect(asked.at(-1)?.request).toMatchObject({
    key: "chat",
    conversation: "new",
  });
});

test("another part of the app opens an area, and Back goes to the first page", async () => {
  await show({ areaAsked: { key: "timers", at: 1 } });
  expect(asked.at(-1)).toMatchObject({
    request: { key: "timers" },
    shown: true,
  });
  await key("Escape");
  expect(page.textContent).toContain("Clipboard");
});

test("a list takes the place of a chip", async () => {
  const chips = () =>
    page.querySelector("[data-launcher-head]")?.textContent ?? "";
  expect(chips()).toContain("Timeline");
  await press("Change the four chips");
  const tile = (name: string) =>
    act(async () =>
      page.querySelector<HTMLElement>(`[data-tile="${name}"]`)?.click(),
    );
  // One of the four is the place, the next touch says what comes there.
  await tile("timeline");
  await tile("list:g");
  expect(chips()).toContain("Groceries");
  expect(chips()).not.toContain("Timeline");
});

test("a computer that home does not know is set up again from the first row", async () => {
  let opened = 0;
  await show({ setUpNeeded: true, onOpenSettings: () => opened++ });
  await key("Enter");
  expect(opened).toBe(1);
});

test("the keyboard goes to the bar of a chat, and into any other area", async () => {
  await press("Chats");
  await press("What is on for tomorrow?");
  const bar = document.activeElement;
  expect(bar?.tagName).toBe("TEXTAREA");
  await act(async () => {
    const pressed = { key: "Escape", bubbles: true, cancelable: true };
    bar?.dispatchEvent(new KeyboardEvent("keydown", pressed));
  });
  expect(document.activeElement).toBe(line());
  await key("Escape");
  await press("Timeline");
  expect(document.activeElement).toBe(page.querySelector("[data-area]"));
});

test("leaving an area closes the sheet in it", async () => {
  sheetOpen = true;
  await press("Timeline");
  expect(page.querySelector('[role="dialog"]')).not.toBeNull();
  await type("weekend");
  expect(asked.at(-1)?.shown).toBe(false);
  expect(page.querySelector('[role="dialog"]')).toBeNull();
});

test("a device that home removed shows nothing of its person any more", async () => {
  await press("Timeline");
  await type("a secret");
  await act(async () => {
    for (const listener of [...(listeners.get("session.welcome") ?? [])])
      listener({
        server_version: "1",
        household_name: "Home",
        version: { major: 1 },
      });
  });
  expect(closed).toBe(1);
  expect(line().value).toBe("");
  expect(page.querySelector("[data-area]")).toBeNull();
});

test("one list is found by its name on the first page, also from an area", async () => {
  await press("Timeline");
  expect(asked.at(-1)?.request.key).toBe("timeline");
  await type("weekend");
  expect(asked.at(-1)?.shown).toBe(false);
  await key("Enter");
  expect(asked.at(-1)).toMatchObject({
    request: { key: "list:w" },
    shown: true,
  });
});

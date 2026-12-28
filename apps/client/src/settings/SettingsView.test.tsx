// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { fakeListeningApi } from "./listening";
import { SettingsView, type SettingsViewProps } from "./SettingsView";
import { fakeSettingsStore } from "./store";

let wide = false;
const followers = new Set<() => void>();

function setWide(next: boolean) {
  wide = next;
  act(() => {
    for (const follow of followers) follow();
  });
}

beforeEach(() => {
  wide = false;
  followers.clear();
  // jsdom has neither; the components ask for them.
  window.matchMedia = (query: string) =>
    ({
      media: query,
      get matches() {
        return query === "(min-width: 768px)" && wide;
      },
      addEventListener: (_: string, follow: () => void) =>
        followers.add(follow),
      removeEventListener: (_: string, follow: () => void) =>
        followers.delete(follow),
    }) as unknown as MediaQueryList;
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});
afterEach(cleanup);

async function open(
  onLeave = vi.fn(),
  ownWindow?: SettingsViewProps["ownWindow"],
) {
  render(
    <ReducedMotionProvider reduced>
      <SettingsView
        ownWindow={ownWindow}
        store={fakeSettingsStore()}
        listeningApi={fakeListeningApi()}
        onLeave={onLeave}
      />
    </ReducedMotionProvider>,
  );
  await screen.findByRole("navigation", { name: "Settings groups" });
  return onLeave;
}

const look = () => screen.getByRole("button", { name: "Look" });
const back = () => screen.queryByRole("button", { name: "Settings" });
const pressEsc = () => fireEvent.keyDown(document.body, { key: "Escape" });

test("narrow: the list, then the page, and back with the link or Escape", async () => {
  const onLeave = await open();
  expect(back()).toBeNull();
  fireEvent.click(look());
  expect(document.activeElement).toBe(back());
  fireEvent.click(back() as HTMLElement);
  expect(back()).toBeNull();
  expect(document.activeElement).toBe(look());

  fireEvent.click(look());
  pressEsc();
  expect(back()).toBeNull();
  expect(onLeave).not.toHaveBeenCalled();
  pressEsc();
  expect(onLeave).toHaveBeenCalledOnce();
});

test("a window made narrow takes the focus of a group to the way back, and no other", async () => {
  wide = true;
  await open();
  const toggle = screen.getByRole("switch", { name: "Reduced motion" });
  toggle.focus();
  setWide(false);
  expect(document.activeElement).toBe(toggle);
  setWide(true);
  look().focus();
  setWide(false);
  expect(document.activeElement).toBe(back());
  // And from the way back to the group again.
  setWide(true);
  expect(document.activeElement).toBe(look());
});

test("a window of its own has the person at the foot, and keeps the focus when narrow", async () => {
  wide = true;
  const person = { name: "Robin", initial: "R", accent: "tide" as const };
  await open(undefined, { person });
  expect(screen.getByText("Robin")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "About" }));
  fireEvent.click(look());
  look().focus();
  setWide(false);
  expect(document.activeElement).toBe(back());
  setWide(true);
  expect(document.activeElement).toBe(look());
});

test.each([
  ["in the app", undefined],
  ["in a window of its own", {}],
])(
  "a window made narrow keeps the page, with what was changed: %s",
  async (_, ownWindow) => {
    wide = true;
    await open(undefined, ownWindow);
    expect(back()).toBeNull();
    const toggle = screen.getByRole("switch", { name: "Reduced motion" });
    fireEvent.click(toggle);
    setWide(false);
    expect(back()).not.toBeNull();
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    // The list has the Save bar too, so the change is not out of sight.
    fireEvent.click(back() as HTMLElement);
    expect(screen.getByRole("button", { name: /^Save/ })).toBeTruthy();
  },
);

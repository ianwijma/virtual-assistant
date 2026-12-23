// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { Frame } from "./Frame";

// How the fake server answers a save of a person's routing: when, and how.
const server = vi.hoisted(() => ({
  refuses: false,
  reply: Promise.resolve(),
}));

vi.mock("../pages/features", async (importOriginal) => {
  const real = await importOriginal<typeof import("../pages/features")>();
  return {
    ...real,
    createFakeFeaturesInterface: () => {
      const features = real.createFakeFeaturesInterface();
      const save = features.saveRouting.bind(features);
      features.saveRouting = async (email, routing) => {
        await server.reply;
        if (server.refuses) throw new Error("The server said no.");
        return save(email, routing);
      };
      return features;
    },
  };
});

afterEach(cleanup);

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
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
});

// In a test the frame runs on the fakes, so the bridge is never asked.
const bridge = {
  request: () => new Promise(() => {}),
  on: () => () => {},
  send: () => {},
} as unknown as Bridge;

const leaveSheet = () => screen.queryByText("Save your changes?");
const press = (name: string | RegExp) =>
  userEvent.click(screen.getByRole("button", { name }));

// The save bar has a Save and a Discard too: the sheet's come last.
const pressOnSheet = (name: string) =>
  userEvent.click(
    screen.getAllByRole("button", { name }).at(-1) as HTMLElement,
  );

const heading = () => screen.getByRole("heading", { level: 2 }).textContent;

/** Holds the server's answers back until the returned function is called. */
function holdReply() {
  let release = () => {};
  server.reply = new Promise((resolve) => {
    release = resolve;
  });
  return () => act(async () => release());
}

async function changedNotifications() {
  render(
    <ReducedMotionProvider reduced>
      <Frame bridge={bridge} opened={{ householdName: "Home" }} />
    </ReducedMotionProvider>,
  );
  await press(/^Notifications/);
  await userEvent.click(
    await screen.findByRole("button", { name: "Add a rule" }),
  );
}

test("Discard on the leave sheet goes on", async () => {
  server.refuses = false;
  await changedNotifications();
  await press(/^Timers/);
  expect(leaveSheet()).not.toBeNull();
  await pressOnSheet("Discard");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Timers");
  // Nothing stays "changed" for the next page.
  await press(/^Lists/);
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Lists");
});

test("a failed Save stays, a good Save goes on", async () => {
  server.refuses = true;
  await changedNotifications();
  await press(/^Timers/);
  await pressOnSheet("Save");
  await screen.findByText("The server said no.");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe(
    "Notifications",
  );

  server.refuses = false;
  await press(/^Timers/);
  expect(leaveSheet()).not.toBeNull();
  await pressOnSheet("Save");
  await waitFor(() =>
    expect(screen.getByRole("heading", { level: 2 }).textContent).toBe(
      "Timers",
    ),
  );
});

test("an edit undone while the Save is pending stays", async () => {
  server.refuses = false;
  const reply = holdReply();
  await changedNotifications();
  await press(/^Timers/);
  await pressOnSheet("Save");
  await userEvent.click(
    screen
      .getAllByRole("button", { name: "Remove the rule for Everything" })
      .at(-1) as HTMLElement,
  );
  // Nothing goes on before the server has replied.
  expect(heading()).toBe("Notifications");
  await reply();
  expect(heading()).toBe("Notifications");
});

test("the sheet's Save waits for a save that already runs", async () => {
  server.refuses = false;
  const reply = holdReply();
  await changedNotifications();
  await press("Save");
  await press(/^Timers/);
  await pressOnSheet("Save");
  expect(heading()).toBe("Notifications");
  await reply();
  expect(heading()).toBe("Timers");
});

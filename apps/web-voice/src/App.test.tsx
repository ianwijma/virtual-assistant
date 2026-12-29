// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { createBridge } from "@heem/bridge";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { App } from "./App";

afterEach(cleanup);

/** A bridge whose server says what the test tells it to. */
function openTestBridge(): { bridge: Bridge; say(text: string): void } {
  let receive: (text: string) => void = () => {};
  const bridge = createBridge({
    start: (give) => {
      receive = give;
    },
    post: () => {},
    close: () => {},
  });
  return { bridge, say: (text) => act(() => receive(text)) };
}

const envelope = (type: string, body: unknown) =>
  JSON.stringify({ type, id: 1, body });

test("the page follows the connection to its server", () => {
  const { bridge, say } = openTestBridge();
  render(<App bridge={bridge} />);
  expect(screen.getByRole("status").textContent).toBe("Connecting…");

  say(envelope("session.welcome", { household_name: "Casa Test" }));
  expect(screen.getByRole("heading").textContent).toBe("Casa Test");
  expect(screen.getByRole("status").textContent).toBe("Connected.");

  say(envelope("session.connect_failed", {}));
  expect(screen.getByText(/Home cannot be reached/)).toBeDefined();

  say(envelope("session.welcome", { household_name: "Casa Test" }));
  expect(screen.queryByText(/Home cannot be reached/)).toBeNull();
});

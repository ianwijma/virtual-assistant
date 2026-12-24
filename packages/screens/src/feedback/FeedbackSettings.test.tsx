// @vitest-environment jsdom

import type { Bridge, FeedbackKind, FeedbackOutcome } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { FeedbackSettings } from "./FeedbackSettings";

afterEach(cleanup);

// jsdom has no matchMedia; the components ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

function Settings({ bridge }: { bridge: Bridge }) {
  const [page, setPage] = useState<FeedbackKind>();
  return (
    <ReducedMotionProvider reduced>
      <FeedbackSettings
        bridge={bridge}
        deviceForm="desktop"
        page={page}
        onPageChange={setPage}
        shown={["bug_report", "suggestion"]}
      />
    </ReducedMotionProvider>
  );
}

test("refused keeps the words and their key; new words get a new key", async () => {
  const keys: string[] = [];
  let outcome: FeedbackOutcome = { type: "refused", reason: "no" };
  const bridge = {
    send: () => 0,
    on: () => () => {},
    request: async (type: string, body: { device_report_key: string }) => {
      // The rows also read what waits for home.
      if (type !== "device_copy.feedback_file") {
        return { type: "none", id: 1, body: {} };
      }
      keys.push(body.device_report_key);
      return {
        type: "device_copy.feedback_outcome",
        id: 1,
        body: { outcome },
      };
    },
  } as unknown as Bridge;
  render(<Settings bridge={bridge} />);
  // There before there is anything to announce.
  const line = screen.getByRole("status");
  expect(line.textContent).toBe("");

  fireEvent.click(screen.getByText("Report a bug"));
  const words = () => screen.getByRole<HTMLTextAreaElement>("textbox");
  const send = () =>
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
  const refused = () => screen.findByRole("alert");

  fireEvent.change(words(), { target: { value: "It stops" } });
  send();
  await refused();
  expect(words().value).toBe("It stops");
  send();
  await waitFor(() => expect(keys).toHaveLength(2));
  await refused();
  expect(keys[1]).toBe(keys[0]);

  outcome = { type: "sent" };
  fireEvent.change(words(), { target: { value: "It stops at night" } });
  send();
  await waitFor(() =>
    expect(line.textContent).toBe(
      "Bug report sent. An admin looks at it first.",
    ),
  );
  expect(keys[2]).not.toBe(keys[0]);
  expect(screen.getByRole("status")).toBe(line);
});

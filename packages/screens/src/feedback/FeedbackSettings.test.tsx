// @vitest-environment jsdom

import type { Bridge, FeedbackKind, FeedbackOutcome } from "@heem/bridge";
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

function Settings({ bridge, active }: { bridge: Bridge; active?: boolean }) {
  const [page, setPage] = useState<FeedbackKind>();
  return (
    <ReducedMotionProvider reduced>
      <FeedbackSettings
        bridge={bridge}
        deviceForm="desktop"
        page={page}
        onPageChange={setPage}
        shown={["bug_report", "suggestion"]}
        active={active}
      />
    </ReducedMotionProvider>
  );
}

test("the same words keep their key, until home refuses them", async () => {
  const keys: string[] = [];
  const dropped: string[] = [];
  let outcome: FeedbackOutcome = { type: "not_sent" };
  const bridge = {
    send: (_type: string, body: { device_report_key?: string }) => {
      if (body.device_report_key) {
        dropped.push(body.device_report_key);
        // Only once the refusal is on the page.
        expect(screen.queryByRole("alert")).not.toBeNull();
      }
      return 0;
    },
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
  expect(dropped).toEqual([]);

  outcome = { type: "refused", reason: "no" };
  send();
  await waitFor(() => expect(dropped).toEqual([keys[0]]));

  outcome = { type: "sent" };
  send();
  await waitFor(() =>
    expect(line.textContent).toBe(
      "Bug report sent. An admin looks at it first.",
    ),
  );
  // The same words after a refusal are a new report.
  expect(keys[3]).not.toBe(keys[0]);
  expect(screen.getByRole("status")).toBe(line);
});

/** A page that sent its words; home's answer is given by hand. */
function sentPage() {
  const sent: string[] = [];
  let answer: (outcome: FeedbackOutcome) => void = () => {};
  const bridge = {
    send: (type: string) => {
      sent.push(type);
      return 0;
    },
    on: () => () => {},
    request: (type: string) =>
      type !== "device_copy.feedback_file"
        ? Promise.resolve({ type: "none", id: 1, body: {} })
        : new Promise((resolve) => {
            answer = (outcome) =>
              resolve({
                type: "device_copy.feedback_outcome",
                id: 1,
                body: { outcome },
              });
          }),
  } as unknown as Bridge;
  const { rerender } = render(<Settings bridge={bridge} />);

  fireEvent.click(screen.getByText("Report a bug"));
  fireEvent.change(screen.getByRole("textbox"), {
    target: { value: "It stops" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  return {
    sent,
    cover: (covered: boolean) =>
      rerender(<Settings bridge={bridge} active={!covered} />),
    refuse: () => answer({ type: "refused", reason: "no" }),
    leave: () =>
      fireEvent.click(
        screen.getByText("Feedback", { selector: "button *, button" }),
      ),
  };
}

test("a refusal behind the card list is dropped once it is seen", async () => {
  const { sent, cover, refuse } = sentPage();
  cover(true);
  await act(async () => refuse());
  // Longer than the two frames a page in sight waits.
  await act(() => new Promise((resolve) => setTimeout(resolve, 200)));
  expect(screen.queryByRole("alert")).not.toBeNull();
  expect(sent).not.toContain("device_copy.feedback_drop");

  cover(false);
  // In sight, but not painted yet.
  expect(sent).not.toContain("device_copy.feedback_drop");
  await waitFor(() => expect(sent).toContain("device_copy.feedback_drop"));
});

test.each(["before the answer", "before the refusal was drawn"])(
  "a page that was left %s shows no refusal and sends no drop",
  async (when) => {
    const { sent, refuse, leave } = sentPage();
    if (when === "before the answer") leave();
    await act(async () => {
      refuse();
      if (when === "before the answer") return;
      // The page has handled the answer; React draws when `act` ends.
      await new Promise((resolve) => setTimeout(resolve));
      expect(screen.queryByRole("alert")).toBeNull();
      leave();
    });
    fireEvent.click(screen.getByText("Report a bug"));

    expect(screen.queryByRole("alert")).toBeNull();
    const words = screen.getByRole<HTMLTextAreaElement>("textbox");
    // The core has the report, so the form is empty again.
    expect(words.value).toBe("");
    expect(words.disabled).toBe(false);
    expect(sent).not.toContain("device_copy.feedback_drop");
  },
);

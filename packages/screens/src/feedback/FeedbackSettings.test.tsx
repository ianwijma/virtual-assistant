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

const goBack = () =>
  fireEvent.click(
    screen.getByText("Feedback", { selector: "button *, button" }),
  );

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

test("the same words keep their key, and changed ones replace a refused report", async () => {
  const keys: string[] = [];
  const replaced: (string | undefined)[] = [];
  let outcome: FeedbackOutcome = { type: "not_sent" };
  const bridge = {
    send: () => 0,
    on: () => () => {},
    request: async (
      type: string,
      body: { device_report_key: string; replaces_device_report_key?: string },
    ) => {
      // The rows also read what waits for home.
      if (type !== "device_copy.feedback_file") {
        return { type: "none", id: 1, body: {} };
      }
      keys.push(body.device_report_key);
      replaced.push(body.replaces_device_report_key);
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

  outcome = { type: "refused", reason: "no" };
  send();
  await waitFor(() => expect(keys).toHaveLength(3));
  await refused();
  expect(replaced).toEqual([undefined, undefined, undefined]);

  // Going back and opening the page again keeps the words and their key.
  goBack();
  fireEvent.click(screen.getByText("Report a bug"));
  expect(words().value).toBe("It stops");
  send();
  await waitFor(() => expect(keys).toHaveLength(4));
  await refused();
  expect(keys[3]).toBe(keys[0]);
  expect(replaced[3]).toBeUndefined();

  // Changed words are a new report, in place of the refused one.
  fireEvent.change(words(), { target: { value: "It stops often" } });
  send();
  await waitFor(() => expect(keys).toHaveLength(5));
  await refused();
  expect(keys[4]).not.toBe(keys[0]);
  expect(replaced[4]).toBe(keys[0]);

  // An emptied field starts another report, which replaces nothing.
  fireEvent.change(words(), { target: { value: "" } });
  fireEvent.change(words(), { target: { value: "It is slow" } });
  outcome = { type: "sent" };
  send();
  await waitFor(() =>
    expect(line.textContent).toBe(
      "Bug report sent. An admin looks at it first.",
    ),
  );
  expect(new Set([keys[0], keys[4], keys[5]]).size).toBe(3);
  expect(replaced[5]).toBeUndefined();
  expect(screen.getByRole("status")).toBe(line);
});

test("words the core keeps the same keep their key", async () => {
  const keys: string[] = [];
  const bridge = {
    send: () => 0,
    on: () => () => {},
    request: async (type: string, body: { device_report_key: string }) => {
      if (type !== "device_copy.feedback_file") {
        return { type: "none", id: 1, body: {} };
      }
      keys.push(body.device_report_key);
      return {
        type: "device_copy.feedback_outcome",
        id: 1,
        body: { outcome: { type: "not_sent" } },
      };
    },
  } as unknown as Bridge;
  render(<Settings bridge={bridge} />);

  fireEvent.click(screen.getByText("Report a bug"));
  for (const [sends, value] of ["It stops", " It stops \u0085"].entries()) {
    fireEvent.change(screen.getByRole("textbox"), { target: { value } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => expect(keys).toHaveLength(sends + 1));
    await screen.findByRole("alert");
  }
  expect(keys[1]).toBe(keys[0]);
});

test("a page that was left shows no refusal, and its report stays", async () => {
  const replaced: (string | undefined)[] = [];
  let answer: (outcome: FeedbackOutcome) => void = () => {};
  const bridge = {
    send: () => 0,
    on: () => () => {},
    request: (type: string, body: { replaces_device_report_key?: string }) => {
      if (type !== "device_copy.feedback_file") {
        return Promise.resolve({ type: "none", id: 1, body: {} });
      }
      replaced.push(body.replaces_device_report_key);
      return new Promise((resolve) => {
        answer = (outcome) =>
          resolve({
            type: "device_copy.feedback_outcome",
            id: 1,
            body: { outcome },
          });
      });
    },
  } as unknown as Bridge;
  render(<Settings bridge={bridge} />);

  const openAndSend = (words: string) => {
    fireEvent.click(screen.getByText("Report a bug"));
    fireEvent.change(screen.getByRole("textbox"), { target: { value: words } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
  };
  openAndSend("It stops");
  goBack();
  await act(async () => answer({ type: "refused", reason: "no" }));
  fireEvent.click(screen.getByText("Report a bug"));

  expect(screen.queryByRole("alert")).toBeNull();
  const words = screen.getByRole<HTMLTextAreaElement>("textbox");
  // The core has the report, so the form is empty again.
  expect(words.value).toBe("");
  expect(words.disabled).toBe(false);

  // What is written next is another report.
  goBack();
  openAndSend("It is slow");
  expect(replaced).toEqual([undefined, undefined]);
});

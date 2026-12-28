// @vitest-environment jsdom

import type { Bridge, EmailReference, Notification } from "@heem/bridge";
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { WordsReport } from "../chat/useKeptConversations";
import { hasEmailButtons, opensEmail } from "./opensEmail";
import { useEmail } from "./useEmail";
import { refusedNotice, unsureNotice, useEmailWords } from "./useEmailWords";

afterEach(cleanup);

const emailA: EmailReference = { kind: "email", email_id: "a" };
const emailB: EmailReference = { kind: "email", email_id: "b" };
const about = {
  about: { email: emailA, purpose: "reply" },
  from: "Sam",
  subject: "Friday",
} as const;

test("which New email row opens its email", () => {
  const row = (title: string, type: "person" | "household" = "person") =>
    ({ source_name: "email", title, owner: { type } }) as Notification;
  const household = row("New email", "household");
  expect(opensEmail(row("New email"), "bob")).toBe(false);
  expect(opensEmail(household, "bob")).toBe(true);
  expect(hasEmailButtons(household, "bob")).toBe(false);
  // A household device has no person.
  expect(opensEmail(household, "")).toBe(false);
  expect(opensEmail(row(""), "bob")).toBe(false);
  expect(hasEmailButtons(row("Sam Visser"), "bob")).toBe(true);
});

test("refused words wait for their assistant's empty bar", () => {
  const listeners = new Map<
    string,
    (body: unknown, envelope: unknown) => void
  >();
  let sent = 0;
  const bridge = {
    send: () => ++sent,
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, listener);
      return () => {};
    },
  } as unknown as Bridge;
  const { result, rerender } = renderHook(
    (assistant: string) => useEmailWords(bridge, assistant, () => {}),
    { initialProps: "juno" },
  );
  act(() => result.current.start(about));
  act(() => result.current.send("Friday works"));
  act(() => result.current.setDraft("Newer words"));
  act(() => listeners.get("email.turn_busy")?.({}, { re: 1 }));
  expect(result.current.draft).toBe("Newer words");

  rerender("max");
  expect(result.current.draft).toBe("");
  expect(result.current.about).toBeUndefined();

  rerender("juno");
  expect(result.current.draft).toBe("Newer words");
  act(() => result.current.setDraft(""));
  expect(result.current.draft).toBe("Friday works");
  expect(result.current.about).toEqual(about);

  // A second press while the first is on its way sends nothing.
  act(() => result.current.summarise(emailA));
  act(() => result.current.summarise(emailA));
  expect(sent).toBe(2);
  // An earlier turn that ends is not this summary's: only its own start is.
  act(() => listeners.get("voice.state")?.({ state: "idle" }, {}));
  act(() => result.current.summarise(emailA));
  expect(sent).toBe(2);
  act(() => listeners.get("email.summary_started")?.({}, { re: 2 }));
  act(() => result.current.summarise(emailA));
  expect(sent).toBe(3);
});

test("plain words that home refuses, or that never went, come back with a notice", () => {
  let refuse = (_body: unknown, _envelope: unknown) => {};
  const bridge = {
    on: (type: string, listener: typeof refuse) => {
      if (type === "permission.denied") refuse = listener;
      return () => {};
    },
  } as unknown as Bridge;
  const reports: WordsReport[] = [];
  const { result } = renderHook(() =>
    useEmailWords(bridge, "juno", (_, report) => reports.push(report)),
  );
  act(() => result.current.send("Eggs"));
  act(() => reports[0]?.onSent(5));
  act(() => refuse({}, { re: 4 }));
  expect(result.current.draft).toBe("");
  act(() => refuse({}, { re: 5 }));
  expect(result.current.draft).toBe("Eggs");
  expect(result.current.notice).toBe(refusedNotice);

  act(() => result.current.setDraft(""));
  act(() => result.current.send("Milk"));
  expect(result.current.notice).toBeUndefined();
  act(() => reports[1]?.notSent("unsure"));
  expect(result.current.draft).toBe("Milk");
  expect(result.current.notice).toBe(unsureNotice);
});

test("another email never shows the details of the one before", async () => {
  const bridge = {
    request: () => new Promise(() => {}),
    on: () => () => {},
  } as unknown as Bridge;
  const answered = {
    ...bridge,
    request: async () => ({
      type: "email.email",
      body: { email: { email_id: "a" } },
    }),
  } as unknown as Bridge;
  const drawn: [string, unknown][] = [];
  const { rerender } = renderHook(
    ({ from, email }: { from: Bridge; email: EmailReference }) => {
      const kept = useEmail(from, email);
      drawn.push([email.kind === "email" ? email.email_id : "", kept]);
    },
    { initialProps: { from: answered, email: emailA } },
  );
  await act(async () => {});
  expect(drawn.at(-1)).toEqual(["a", { email_id: "a" }]);
  rerender({ from: bridge, email: emailB });
  const second = drawn.filter(([id]) => id === "b");
  expect(second.length).toBeGreaterThan(0);
  expect(second.every(([, kept]) => kept === "loading")).toBe(true);
});

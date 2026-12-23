// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import {
  CardHost,
  ComposedCard,
  cardsCatalogId,
  ReducedMotionProvider,
} from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { notificationCards } from "./notificationCards";

afterEach(cleanup);

beforeAll(() => {
  // jsdom has neither; the components ask for them.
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
});

const approval = {
  notification_id: "a1",
  owner: { type: "person", person: "p1" },
  kind: "approval",
  source_name: "assistant",
  title: "Send a notification to Sam.",
  body: "",
  arrived_at: 0,
  section: "needs_attention",
  needs_answer: true,
  seen_by: [],
  waiting_for_source: false,
};

function card(component: string, rest: Record<string, unknown>, data = {}) {
  return [
    {
      version: "1.0",
      createSurface: {
        surfaceId: "card-1",
        components: [
          { id: "root", component, "@catalogId": cardsCatalogId, ...rest },
        ],
        dataModel: data,
      },
    },
  ];
}

function showApproval(connected = true) {
  const sent: [string, unknown][] = [];
  const listeners = new Map<
    string,
    (body: unknown, envelope?: { re?: number }) => void
  >();
  const bridge = {
    send: (type: string, body: unknown) => {
      sent.push([type, body]);
      return sent.length;
    },
    on: (
      type: string,
      listener: (body: unknown, envelope?: { re?: number }) => void,
    ) => {
      listeners.set(type, listener);
      if (type === "notifications.delivered") {
        listener({ notification: approval });
      }
      return () => {};
    },
  } as unknown as Bridge;
  const parts = {
    notificationCard: notificationCards(bridge, () => connected),
  };
  const messages = card("ApprovalPrompt", { notification_id: "a1" });
  render(
    <ReducedMotionProvider reduced>
      <CardHost parts={parts}>
        <ComposedCard messages={messages} />
      </CardHost>
    </ReducedMotionProvider>,
  );
  const settle = (answer: string) =>
    act(() =>
      listeners.get("notifications.changed")?.({
        notification: {
          ...approval,
          section: "settled",
          answer_text: answer,
        },
      }),
    );
  const reconnect = () => act(() => listeners.get("session.welcome")?.({}));
  /** The core had no connection for the last message. */
  const refuse = () =>
    act(() =>
      listeners.get("notifications.answer_not_sent")?.({}, { re: sent.length }),
    );
  return { sent, settle, reconnect, refuse };
}

test("without a connection nothing is sent", async () => {
  const { sent } = showApproval(false);
  await screen.findByText(approval.title);
  fireEvent.click(button("Approve"));
  expect(screen.getByText("Not sent. Try again.")).toBeTruthy();
  expect(sent).toEqual([]);
  expect(button("Deny")).toBeTruthy();
});

test("an answer the core could not send leaves both buttons", async () => {
  const { refuse } = showApproval();
  await screen.findByText(approval.title);
  fireEvent.click(button("Approve"));
  refuse();
  expect(screen.getByText("Not sent. Try again.")).toBeTruthy();
  expect(button("Approve")).toBeTruthy();
  expect(button("Deny")).toBeTruthy();
});

test("after Approve, a returning connection offers no Deny", async () => {
  const { sent, reconnect } = showApproval();
  await screen.findByText(approval.title);
  fireEvent.click(button("Approve"));
  fireEvent.click(button("Deny"));
  reconnect();
  expect(screen.getByText("No reply from home yet.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Deny" })).toBeNull();
  fireEvent.click(button("Approve again"));
  expect(sent.map(([, body]) => body)).toEqual(
    Array(2).fill({ notification_id: "a1", action: { type: "approve" } }),
  );
});

const button = (name: string) =>
  screen.getByRole<HTMLButtonElement>("button", { name });

test.each([
  ["Approve", "approve", "Approved"],
  ["Deny", "refuse", "Refused"],
])(
  "%s sends one answer and shows it only once the server has it",
  async (name, type, answer) => {
    const { sent, settle } = showApproval();
    await screen.findByText(approval.title);
    fireEvent.click(button(name));
    fireEvent.click(button(name));
    expect(sent).toEqual([
      ["notifications.acted", { notification_id: "a1", action: { type } }],
    ]);
    expect(screen.queryByText(answer)).toBeNull();
    settle(answer);
    expect(screen.getByText(answer)).toBeTruthy();
    expect(screen.queryByRole("button", { name })).toBeNull();
  },
);

test("an answer given elsewhere shows on the card", async () => {
  const { sent, settle } = showApproval();
  await screen.findByText(approval.title);
  settle("Approved");
  expect(screen.getByText("Approved")).toBeTruthy();
  expect(sent).toEqual([]);
});

test("the picked person goes into the card's data", async () => {
  const changed = vi.fn();
  const messages = card(
    "PersonPicker",
    {
      label: "Who?",
      choice: { "@path": "/who" },
      several: false,
      allow_guest: false,
      choices: [
        { id: "Sam", name: "Sam" },
        { id: "Ada", name: "Ada" },
      ],
    },
    { who: [] },
  );
  render(
    <ReducedMotionProvider reduced>
      <ComposedCard messages={messages} onValuesChange={changed} />
    </ReducedMotionProvider>,
  );
  fireEvent.click(await screen.findByRole("radio", { name: /Ada/ }));
  expect(changed).toHaveBeenLastCalledWith({ who: ["Ada"] });
});

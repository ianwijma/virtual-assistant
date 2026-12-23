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

function showApproval() {
  const sent: [string, unknown][] = [];
  const listeners = new Map<string, (body: unknown) => void>();
  const bridge = {
    send: (type: string, body: unknown) => {
      sent.push([type, body]);
      return 0;
    },
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, listener);
      if (type === "notifications.delivered") {
        listener({ notification: approval });
      }
      return () => {};
    },
  } as unknown as Bridge;
  const parts = { notificationCard: notificationCards(bridge) };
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
  return { sent, settle };
}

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

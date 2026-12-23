// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { ChatScreen } from "./ChatScreen";
import { useConversation } from "./useConversation";

const basicId =
  "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

beforeAll(() => {
  // jsdom has neither; the core components ask for them.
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

afterEach(cleanup);

/** A bridge that records what is sent and lets a test bring a message. */
function fakeBridge() {
  const sent: [string, unknown][] = [];
  const listeners = new Map<
    string,
    ((body: unknown, envelope: unknown) => void)[]
  >();
  const bridge = {
    send: (type: string, body: unknown) => sent.push([type, body]),
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, [...(listeners.get(type) ?? []), listener]);
      return () => {};
    },
  } as unknown as Bridge;
  const bring = (type: string, body: unknown) =>
    act(() => {
      for (const listener of listeners.get(type) ?? []) {
        listener(body, { type, id: 1, body });
      }
    });
  return { bridge, sent, bring };
}

const composed = {
  card_id: "card-1",
  assistant: "juno",
  a2ui_messages: [
    {
      version: "1.0",
      createSurface: {
        surfaceId: "card-1",
        components: [
          { id: "root", component: "Column", children: ["name", "send"] },
          {
            id: "name",
            component: "TextField",
            label: "Name",
            value: { "@path": "/name" },
          },
          {
            id: "send",
            component: "Button",
            child: "words",
            action: { event: { name: "save" } },
          },
          { id: "words", component: "Text", text: "Save" },
        ].map((component) => ({ ...component, "@catalogId": basicId })),
        dataModel: { name: "" },
      },
    },
  ],
};

function Chat({
  bridge,
  open,
  connected,
}: {
  bridge: Bridge;
  open: boolean;
  connected?: boolean;
}) {
  const { entries, sendTyped } = useConversation(bridge, "juno", connected);
  return (
    <ReducedMotionProvider reduced>
      {open ? (
        <ChatScreen
          assistantName="Juno"
          entries={entries}
          widthClass="wide"
          conversations={[]}
          onSend={sendTyped}
        />
      ) : null}
    </ReducedMotionProvider>
  );
}

const nameField = () => screen.findByLabelText<HTMLInputElement>("Name");

test("a card is answered once: no line for the person, and it is switched off", async () => {
  const { bridge, sent, bring } = fakeBridge();
  const view = render(<Chat bridge={bridge} open={false} />);
  // It comes while Chat is closed, and what is entered outlives closing Chat.
  bring("voice.text", {
    line: 1,
    from: "assistant",
    append: "Who?",
    done: true,
  });
  bring("a2ui.card", composed);
  view.rerender(<Chat bridge={bridge} open />);
  fireEvent.change(await nameField(), { target: { value: " Ada " } });
  view.rerender(<Chat bridge={bridge} open={false} />);
  view.rerender(<Chat bridge={bridge} open />);
  expect((await nameField()).value).toBe(" Ada ");

  const save = screen.getByRole("button", { name: "Save" });
  fireEvent.click(save);
  fireEvent.click(save);
  await waitFor(() => expect(sent).toHaveLength(1));
  expect(sent[0]).toEqual([
    "a2ui.answer",
    {
      card_id: "card-1",
      assistant: "juno",
      action_name: "save",
      action_values: {},
      entered_values: { name: " Ada " },
    },
  ]);
  expect((await nameField()).disabled).toBe(true);

  // Refused: one line, and it can be used again.
  bring("a2ui.answer_result", { card_id: "card-1", outcome: "busy" });
  expect((await nameField()).disabled).toBe(false);
  expect(screen.getByRole("alert").textContent).toContain("Try again");

  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(sent).toHaveLength(2));
  bring("a2ui.answer_result", { card_id: "card-1", outcome: "accepted" });
  bring("voice.text", {
    line: 3,
    from: "assistant",
    append: "Thanks",
    done: true,
  });
  expect((await nameField()).disabled).toBe(true);
  expect((await nameField()).value).toBe(" Ada ");
  expect(screen.queryByRole("alert")).toBeNull();
  const bubbles = [...view.container.querySelectorAll("[data-side]")];
  expect(bubbles.map((bubble) => bubble.textContent)).toEqual([
    "Who?",
    "Thanks",
  ]);
});

test("an answer that cannot go, or gets no result, says so; a late result counts", async () => {
  const { bridge, sent, bring } = fakeBridge();
  const view = render(<Chat bridge={bridge} open connected={false} />);
  bring("a2ui.card", { ...composed, card_id: "other", assistant: "mira" });
  bring("a2ui.card", composed);
  // Only this assistant's card is here.
  expect(await screen.findAllByLabelText("Name")).toHaveLength(1);
  const press = () =>
    act(async () => screen.getByRole("button", { name: "Save" }).click());
  await press();
  expect(sent).toHaveLength(0);
  expect(screen.getByRole("alert").textContent).toBe("Not sent. Try again.");

  view.rerender(<Chat bridge={bridge} open connected />);
  vi.useFakeTimers();
  try {
    await press();
    expect(sent).toHaveLength(1);
    expect(screen.queryByRole("alert")).toBeNull();
    act(() => vi.advanceTimersByTime(30_000));
    expect(screen.getByRole("alert").textContent).toBe("Not sent. Try again.");
  } finally {
    vi.useRealTimers();
  }
  bring("a2ui.answer_result", { card_id: "card-1", outcome: "accepted" });
  expect((await nameField()).disabled).toBe(true);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a lost connection opens a waiting card again", async () => {
  const { bridge, sent, bring } = fakeBridge();
  render(<Chat bridge={bridge} open />);
  bring("a2ui.card", composed);
  await nameField();
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(sent).toHaveLength(1));
  bring("session.connect_failed", {});
  expect((await nameField()).disabled).toBe(false);
  expect(screen.getByRole("alert").textContent).toBe("Not sent. Try again.");
});

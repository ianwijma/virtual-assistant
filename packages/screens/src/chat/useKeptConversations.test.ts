// @vitest-environment jsdom

import type { Bridge, ChosenConversation } from "@heem/bridge";
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { useOpenedConversation } from "./useKeptConversations";

const chat = {
  conversationId: "c1",
  assistantId: "juno",
  title: "Eggs",
  lastAt: 0,
  canGoOn: true,
};

/** A core that has the lines of one chat, and says what a test makes it say. */
function core() {
  const listeners = new Map<string, Set<(body: unknown) => void>>();
  const bridge = {
    request: async () => ({
      type: "conversations.lines",
      id: 1,
      body: {
        conversation_id: "c1",
        assistant: "juno",
        lines: [{ line: 1, from: "typed", line_text: "Eggs", said_at: 0 }],
        has_more: false,
      },
    }),
    on: (type: string, listener: (body: unknown) => void) => {
      const all = listeners.get(type) ?? new Set();
      listeners.set(type, all.add(listener));
      return () => all.delete(listener);
    },
  } as unknown as Bridge;
  const say = (type: string, body: unknown) =>
    act(() => {
      for (const listener of listeners.get(type) ?? []) listener(body);
    });
  return { bridge, say };
}

test("a chat stays open when the person is known a moment later, and closes for another", async () => {
  const { bridge } = core();
  const { result, rerender } = renderHook(
    ({ owner }: { owner?: string }) => useOpenedConversation(bridge, owner),
    { initialProps: {} as { owner?: string } },
  );
  act(() => result.current.open(chat));
  rerender({ owner: "p1" });
  await waitFor(() => expect(result.current.opened?.keptLines).toHaveLength(1));
  rerender({ owner: "p2" });
  expect(result.current.opened).toBeUndefined();
});

test("the second words of a new chat wait, and go into the chat of the first", () => {
  const { bridge, say } = core();
  const { result } = renderHook(() => useOpenedConversation(bridge, "p1"));
  act(() => result.current.startNew("juno"));
  const sent: (ChosenConversation | undefined)[] = [];
  const send = () => result.current.sendInto((into) => sent.push(into));
  send();
  send();
  expect(sent).toEqual([{ choice: "new" }]);
  say("conversations.entered", { conversation_id: "c9", assistant: "juno" });
  expect(sent).toEqual([
    { choice: "new" },
    { choice: "kept", conversation_id: "c9" },
  ]);
  expect(result.current.opened?.conversationId).toBe("c9");
});

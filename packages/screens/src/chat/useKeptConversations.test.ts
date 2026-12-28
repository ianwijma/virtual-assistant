// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { useOpenedConversation, type WordsInto } from "./useKeptConversations";

const chat = {
  conversationId: "c1",
  assistantId: "juno",
  title: "Eggs",
  lastAt: 0,
  canGoOn: true,
};

const lines = {
  type: "conversations.lines",
  body: {
    lines: [{ line: 1, from: "typed", line_text: "Eggs", said_at: 0 }],
    has_more: false,
  },
};

type Listener = (body: unknown, envelope: unknown) => void;

/** A core that answers a read of a chat, and says what a test makes it say. */
function core(answer: () => Promise<unknown> = async () => lines) {
  const listeners = new Map<string, Set<Listener>>();
  const bridge = {
    request: answer,
    on: (type: string, listener: Listener) => {
      const all = listeners.get(type) ?? new Set();
      listeners.set(type, all.add(listener));
      return () => all.delete(listener);
    },
  } as unknown as Bridge;
  const say = (type: string, body: unknown, re?: number) =>
    act(() => {
      for (const listener of listeners.get(type) ?? []) listener(body, { re });
    });
  return { bridge, say };
}

/** The opened chat, and a way to send words from it that notes what came of them. */
function openedChat(bridge: Bridge) {
  const { result } = renderHook(() => useOpenedConversation(bridge, "p1"));
  const sent: { words: string; into: WordsInto }[] = [];
  const notSent: string[] = [];
  return {
    now: () => result.current.opened,
    act: (doIt: (chats: typeof result.current) => void) =>
      act(() => doIt(result.current)),
    /** The id of each message is its place among the sent ones, from 1. */
    send: (words: string) =>
      result.current.sendInto(
        (into) => sent.push({ words, into }),
        () => notSent.push(words),
      ),
    sent,
    notSent,
  };
}

const into = (words: string, assistant: string, conversation_id?: string) => ({
  words,
  into: {
    assistant,
    conversation: conversation_id
      ? { choice: "kept", conversation_id }
      : { choice: "new" },
  },
});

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
  const chats = openedChat(bridge);
  chats.act(({ startNew }) => startNew("juno"));
  chats.send("one");
  chats.send("two");
  expect(chats.sent).toEqual([into("one", "juno")]);
  say("conversations.entered", { conversation_id: "c9", assistant: "juno" }, 1);
  expect(chats.sent).toEqual([into("one", "juno"), into("two", "juno", "c9")]);
  expect(chats.now()?.conversationId).toBe("c9");
});

test("a new chat takes only the conversation of its own first words", () => {
  const { bridge, say } = core();
  const chats = openedChat(bridge);
  chats.act(({ startNew }) => startNew("juno"));
  const elsewhere = { conversation_id: "c5", assistant: "juno" };
  // Words of another window, and an answer to no words.
  say("conversations.entered", elsewhere, 700);
  say("conversations.entered", elsewhere);
  chats.send("one");
  say("conversations.entered", elsewhere, 700);
  expect(chats.now()?.conversationId).toBeUndefined();
});

test("waiting words go into their own new chat, also when another one was opened", () => {
  const { bridge, say } = core();
  const chats = openedChat(bridge);
  chats.act(({ startNew }) => startNew("juno"));
  chats.send("one");
  chats.send("two");
  chats.act(({ open }) => open({ ...chat, assistantId: "max" }));
  chats.send("three");
  say("conversations.entered", { conversation_id: "c9", assistant: "juno" }, 1);
  expect(chats.sent).toEqual([
    into("one", "juno"),
    into("three", "max", "c1"),
    into("two", "juno", "c9"),
  ]);
  expect(chats.now()?.conversationId).toBe("c1");
});

test("refused first words give back what waited, and the next words start it", () => {
  const { bridge, say } = core();
  const chats = openedChat(bridge);
  chats.act(({ startNew }) => startNew("juno"));
  chats.send("one");
  chats.send("two");
  say("permission.denied", { reason: "no" }, 1);
  expect(chats.notSent).toEqual(["two"]);
  chats.send("three");
  expect(chats.sent.at(-1)).toEqual(into("three", "juno"));
});

test("words that home did not confirm come back after a lost connection, and are not sent twice", () => {
  const { bridge, say } = core();
  const chats = openedChat(bridge);
  chats.act(({ startNew }) => startNew("juno"));
  chats.send("one");
  chats.send("two");
  say("session.connect_failed", {});
  say("session.welcome", { device: "desk" });
  expect(chats.sent).toHaveLength(1);
  expect(chats.notSent).toEqual(["one", "two"]);
});

test("a chat is read again when words go into it", async () => {
  let reads = 0;
  const { bridge, say } = core(async () => {
    reads += 1;
    return lines;
  });
  const chats = openedChat(bridge);
  chats.act(({ open }) => open(chat));
  await waitFor(() => expect(chats.now()?.keptLines).toHaveLength(1));
  // From another window, in the same chat.
  say("conversations.entered", { conversation_id: "c1", assistant: "juno" });
  expect(reads).toBe(2);
});

test("a read that fails late says nothing about a chat that was read since", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  let failFirst = (_: Error) => {};
  let reads = 0;
  const { bridge, say } = core(() => {
    reads += 1;
    return reads === 1
      ? new Promise((_, reject) => {
          failFirst = reject;
        })
      : Promise.resolve(lines);
  });
  const chats = openedChat(bridge);
  chats.act(({ open }) => open(chat));
  say("session.welcome", { device: "desk" });
  await waitFor(() => expect(chats.now()?.keptLines).toHaveLength(1));
  await act(async () => failFirst(new Error("away")));
  expect(chats.now()?.problem).toBeUndefined();
});

test("without a person no new chat is started", () => {
  const { bridge } = core();
  const { result } = renderHook(() => useOpenedConversation(bridge, undefined));
  act(() => result.current.startNew("juno"));
  expect(result.current.opened).toBeUndefined();
});

test("a chat that could not be read says so, and is read again once home is back", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  let isAway = true;
  const { bridge, say } = core(async () => {
    if (isAway) throw new Error("away");
    return lines;
  });
  const chats = openedChat(bridge);
  chats.act(({ open }) => open(chat));
  await waitFor(() => expect(chats.now()?.problem).toBe("not_read"));
  isAway = false;
  say("session.welcome", { device: "desk" });
  await waitFor(() => expect(chats.now()?.keptLines).toHaveLength(1));
  expect(chats.now()?.problem).toBeUndefined();
});

test("a chat that is gone stays open and takes no words", async () => {
  const { bridge } = core(async () => ({ type: "permission.denied" }));
  const chats = openedChat(bridge);
  chats.act(({ open }) => open(chat));
  await waitFor(() => expect(chats.now()?.problem).toBe("gone"));
  expect(chats.now()).toMatchObject({ conversationId: "c1", canGoOn: false });
});

// How an answer to an approval is sent, for every place that offers one. An
// approval must do what the person last meant, or nothing: without a
// connection nothing is sent, and once an answer may have arrived only that
// same answer can go again.

import type { Bridge } from "@heem/bridge";
import type { ApprovalAnswer } from "@heem/ui";
import { useCallback, useSyncExternalStore } from "react";

/** How long an answer may go without a result before the person is told. */
const ANSWER_WAIT_MS = 10_000;

export type SentApproval = {
  /** The answer that may have arrived. */
  sent?: ApprovalAnswer;
  /** It is on its way: no press is taken. */
  waiting?: boolean;
  /** One line under the buttons. */
  note?: string;
};

const notSent = "Not sent. Try again.";
const noReply = "No reply from home yet.";
const notTaken = "Home did not take this answer.";

type Held = SentApproval & {
  /** The messages the answer went in. */
  messages: Set<number>;
  timer?: ReturnType<typeof setTimeout>;
};

const nothingSent: Held = { messages: new Set() };

function storeFor(bridge: Bridge) {
  const held = new Map<string, Held>();
  const readers = new Set<() => void>();
  const set = (notificationId: string, next: Held) => {
    held.set(notificationId, next);
    for (const reader of readers) reader();
  };
  const get = (notificationId: string) =>
    held.get(notificationId) ?? nothingSent;
  const unsure = (notificationId: string) => {
    const now = get(notificationId);
    if (!now.waiting) return;
    clearTimeout(now.timer);
    set(notificationId, { ...now, waiting: false, note: noReply });
  };
  // The connection went: no result comes for what is on its way.
  const loseResults = () => {
    for (const notificationId of held.keys()) unsure(notificationId);
  };
  bridge.on("session.connect_failed", loseResults);
  bridge.on("session.welcome", loseResults);
  // The answer in this message was not taken.
  const lose = (re: number | undefined, note: string) => {
    if (re === undefined) return;
    for (const [notificationId, now] of held) {
      if (!now.messages.delete(re)) continue;
      clearTimeout(now.timer);
      // An earlier send of the same answer may still be taken.
      set(
        notificationId,
        now.messages.size > 0
          ? { ...now, waiting: false, note: noReply }
          : { messages: now.messages, note },
      );
    }
  };
  bridge.on("permission.denied", (_, { re }) => lose(re, notTaken));
  // The core had no connection, and keeps no answer for later.
  bridge.on("notifications.answer_not_sent", (_, { re }) => lose(re, notSent));
  return {
    get,
    subscribe: (reader: () => void) => {
      readers.add(reader);
      return () => {
        readers.delete(reader);
      };
    },
    answer: (
      notificationId: string,
      answer: ApprovalAnswer,
      connected: boolean,
    ) => {
      const now = get(notificationId);
      if (now.waiting || (now.sent && now.sent !== answer)) return;
      if (!connected) {
        set(notificationId, { ...now, note: notSent });
        return;
      }
      const message = bridge.send("notifications.acted", {
        notification_id: notificationId,
        action: { type: answer },
      });
      set(notificationId, {
        sent: answer,
        waiting: true,
        messages: new Set(now.messages).add(message),
        timer: setTimeout(() => unsure(notificationId), ANSWER_WAIT_MS),
      });
    },
  };
}

const stores = new WeakMap<Bridge, ReturnType<typeof storeFor>>();

/**
 * What was sent for one approval, kept for as long as the page: leaving and
 * coming back does not offer the other answer.
 */
export function useApprovalAnswer(
  bridge: Bridge,
  notificationId: string,
  connected: boolean,
) {
  const store = stores.get(bridge) ?? storeFor(bridge);
  stores.set(bridge, store);
  const sent: SentApproval = useSyncExternalStore(store.subscribe, () =>
    store.get(notificationId),
  );
  const answer = useCallback(
    (chosen: ApprovalAnswer) => store.answer(notificationId, chosen, connected),
    [store, notificationId, connected],
  );
  return { ...sent, answer };
}

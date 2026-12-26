// A person's own replies to emails, from the moment Send is pressed. They are
// kept for as long as the page, so words that were not sent are still there
// when the view was left meanwhile. Nothing is stored or logged.

import type { Bridge, EmailReplyOutcome } from "@heem/bridge";
import { useCallback, useSyncExternalStore } from "react";

/** How long a reply may go without a result: a mail server can be slow. */
const resultWaitMs = 120_000;

export type HeldReply = {
  text: string;
  /** On its way, or what came of it. */
  state: "waiting" | EmailReplyOutcome;
};

/** What each outcome but "sent" says under the field. */
export const outcomeWords: Record<
  Exclude<EmailReplyOutcome, "sent">,
  string
> = {
  no_connection: "Not sent: cannot reach home right now.",
  gone: "Not sent: this email is no longer kept.",
  other_address: "Not sent: the address has changed. Open the email again.",
  already_replied: "Not sent: this email already has a reply.",
  empty: "Not sent: there are no words in it.",
  mail_server_failed: "Not sent: the mail server did not take it. Try again.",
  unknown:
    "It is not known whether this was sent. Check your mailbox before you send it again.",
};

function storeFor(bridge: Bridge) {
  const held = new Map<string, HeldReply>();
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  const readers = new Set<() => void>();
  const tell = () => {
    for (const reader of readers) reader();
  };
  const settle = (id: string, state: EmailReplyOutcome) => {
    const now = held.get(id);
    if (!now) return;
    clearTimeout(timers.get(id));
    timers.delete(id);
    held.set(id, { ...now, state });
    tell();
  };
  bridge.on("email.reply_result", (body) =>
    settle(body.notification_id, body.outcome),
  );
  // The connection went while a reply was on its way. The server may still say
  // what came of it over the next one.
  const lose = () => {
    for (const [id, reply] of held)
      if (reply.state === "waiting") settle(id, "unknown");
  };
  bridge.on("session.connect_failed", lose);
  bridge.on("session.welcome", lose);
  return {
    get: (id: string) => held.get(id),
    subscribe: (reader: () => void) => {
      readers.add(reader);
      return () => {
        readers.delete(reader);
      };
    },
    send: (id: string, address: string, text: string, connected: boolean) => {
      if (held.get(id)?.state === "waiting") return;
      held.set(id, { text, state: connected ? "waiting" : "no_connection" });
      if (connected) {
        timers.set(
          id,
          setTimeout(() => settle(id, "unknown"), resultWaitMs),
        );
        bridge.send("email.reply_send", {
          notification_id: id,
          reply_address: address,
          reply_text: text,
        });
      }
      tell();
    },
    forget: (id: string) => {
      clearTimeout(timers.get(id));
      timers.delete(id);
      if (held.delete(id)) tell();
    },
  };
}

const stores = new WeakMap<Bridge, ReturnType<typeof storeFor>>();

export function emailReplies(bridge: Bridge) {
  const store = stores.get(bridge) ?? storeFor(bridge);
  stores.set(bridge, store);
  return store;
}

/** The reply to one notification's email that was sent and is not done with. */
export function useHeldReply(
  bridge: Bridge,
  notificationId: string,
): HeldReply | undefined {
  const store = emailReplies(bridge);
  return useSyncExternalStore(
    store.subscribe,
    useCallback(() => store.get(notificationId), [store, notificationId]),
  );
}

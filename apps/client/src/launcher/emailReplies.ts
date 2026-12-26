// A person's own replies to emails, from the moment Send is pressed. They are
// kept for as long as the page, so words that were not sent are still there
// when the view was left meanwhile. Nothing is stored or logged.

import type { Bridge, EmailReplyOutcome } from "@heem/bridge";
import { useCallback, useSyncExternalStore } from "react";

/** How long a reply may go without a result: the server's limits are shorter. */
const resultWaitMs = 120_000;

export type HeldReply = {
  /** The very words the state is about. */
  text: string;
  /** On its way, or what came of it. */
  state: "waiting" | EmailReplyOutcome;
};

/** What each outcome but "sent" says above the field. */
export const outcomeWords: Record<
  Exclude<EmailReplyOutcome, "sent">,
  string
> = {
  no_connection: "Not sent: cannot reach home right now.",
  gone: "Not sent: this email is no longer kept.",
  other_address: "Not sent: the address has changed. Open the email again.",
  already_replied: "Not sent: this email already has a reply.",
  on_its_way:
    "Not sent: another reply to this email is on its way. Wait a moment.",
  misleading_address:
    "Not sent: the address of this email holds hidden characters.",
  empty: "Not sent: there are no words in it.",
  mail_server_failed: "Not sent: the mail server did not take it. Try again.",
  sign_in_refused:
    "Not sent: the mail server refused the sign-in. An admin can set a new app password for this mailbox.",
  unknown:
    "It is not known whether this was sent. No copy in your mailbox does not mean that it was not sent.",
};

/**
 * Said in place of "not known" once the notification has an answer: it may be
 * this very text, or a reply of somebody else.
 */
export const hasReplyNowWords =
  "This email has a reply now. The text below will not be sent.";

/** Said when these words were changed after an earlier text went out. */
export const earlierSentWords =
  "Your earlier text was sent after all. The text below was not.";

type Attempt = HeldReply & {
  key: string;
  timer?: ReturnType<typeof setTimeout>;
};

function storeFor(bridge: Bridge) {
  // The reply each notification shows: the last press of Send, or an earlier
  // one that turned out to be sent.
  const held = new Map<string, Attempt>();
  // Every press whose result may still come, by its key.
  const open = new Map<string, { notificationId: string; attempt: Attempt }>();
  const readers = new Set<() => void>();
  const tell = () => {
    for (const reader of readers) reader();
  };
  const settle = (key: string, state: EmailReplyOutcome) => {
    const found = open.get(key);
    if (!found) return;
    const { notificationId, attempt } = found;
    clearTimeout(attempt.timer);
    // "Not known" can still be followed by the real result.
    if (state !== "unknown") open.delete(key);
    // Only a "sent" counts for a press that is not the last one any more.
    if (held.get(notificationId)?.key !== key && state !== "sent") return;
    const next = { ...attempt, state };
    if (state === "unknown") open.set(key, { notificationId, attempt: next });
    held.set(notificationId, next);
    tell();
  };
  bridge.on("email.reply_result", (body) =>
    settle(body.attempt_key, body.outcome),
  );
  // The connection went while a reply was on its way. The server may still say
  // what came of it over the next one.
  const lose = () => {
    for (const [key, { attempt }] of [...open])
      if (attempt.state === "waiting") settle(key, "unknown");
  };
  bridge.on("session.connect_failed", lose);
  bridge.on("session.welcome", lose);
  return {
    get: (id: string): HeldReply | undefined => held.get(id),
    subscribe: (reader: () => void) => {
      readers.add(reader);
      return () => {
        readers.delete(reader);
      };
    },
    send: (id: string, address: string, text: string, connected: boolean) => {
      if (held.get(id)?.state === "waiting") return;
      const key = crypto.randomUUID();
      const attempt: Attempt = {
        key,
        text,
        state: connected ? "waiting" : "no_connection",
      };
      if (connected) {
        attempt.timer = setTimeout(() => settle(key, "unknown"), resultWaitMs);
        open.set(key, { notificationId: id, attempt });
      }
      held.set(id, attempt);
      if (connected)
        bridge.send("email.reply_send", {
          notification_id: id,
          attempt_key: key,
          reply_address: address,
          reply_text: text,
        });
      tell();
    },
    forget: (id: string) => {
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

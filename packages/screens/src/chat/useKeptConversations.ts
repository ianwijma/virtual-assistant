import type {
  Bridge,
  ChosenConversation,
  ConversationLine,
  ConversationSummary as KeptSummary,
  MessageId,
} from "@heem/bridge";
import { useCallback, useEffect, useRef, useState } from "react";
import type { ConversationSummary } from "./ChatScreen";
import type { OpenedConversation } from "./openedConversation";

/** The most pages read at once: 150 conversations, and 500 lines of one. */
const listPages = 5;
const linePages = 10;
/** Home did not answer for this long: the read failed. */
const readWaitMs = 10_000;

/** A conversation in the list, with the assistant it is with. */
export type ListedConversation = ConversationSummary & {
  assistantId: string;
  /** False: it can only be read, as its assistant does not answer here any more. */
  canGoOn: boolean;
};

const listed = (kept: KeptSummary): ListedConversation => ({
  canGoOn: kept.can_go_on,
  conversationId: kept.conversation_id,
  assistantId: kept.assistant,
  title: kept.first_words ?? "Chat",
  lastAt: kept.last_active_at,
});

async function readList(bridge: Bridge): Promise<KeptSummary[] | undefined> {
  const all: KeptSummary[] = [];
  for (let page = 0; page < listPages; page += 1) {
    const last = all.at(-1);
    const answer = await bridge.request("conversations.list", {
      after: last && {
        last_active_at: last.last_active_at,
        conversation_id: last.conversation_id,
      },
    });
    if (answer.type !== "conversations.page") return undefined;
    const { conversations, has_more } = answer.body as {
      conversations: KeptSummary[];
      has_more: boolean;
    };
    all.push(...conversations);
    if (!has_more || conversations.length === 0) break;
  }
  return all;
}

/** The lines of a chat, or that it is not there any more. Rejects when home cannot say. */
async function readLines(
  bridge: Bridge,
  conversation_id: string,
): Promise<ConversationLine[] | "gone"> {
  let all: ConversationLine[] = [];
  for (let page = 0; page < linePages; page += 1) {
    const answer = await bridge.request("conversations.read", {
      conversation_id,
      before_line: all[0]?.line,
    });
    if (answer.type === "permission.denied") return "gone";
    if (answer.type !== "conversations.lines")
      throw new Error(`the answer was ${answer.type}`);
    const { lines, has_more } = answer.body as {
      lines: ConversationLine[];
      has_more: boolean;
    };
    all = [...lines, ...all];
    if (!has_more || lines.length === 0) break;
  }
  return all;
}

function inTime<Answer>(answer: Promise<Answer>): Promise<Answer> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error("home did not answer in time")),
      readWaitMs,
    );
    answer.then(resolve, reject).finally(() => clearTimeout(timer));
  });
}

/**
 * The person's own chats, newest first, read again when one ends or gets words.
 * `owner`: the person, on a device of their own. None: no list. `known`: they
 * were read, so an empty list means that there are none.
 */
export function useConversationList(
  bridge: Bridge,
  owner: string | undefined,
): {
  conversations: ListedConversation[];
  known: boolean;
  reload: () => void;
} {
  const [held, setHeld] = useState<{
    owner?: string;
    conversations: ListedConversation[];
  }>({ conversations: [] });
  const newest = useRef(0);
  const reload = useCallback(() => {
    if (!owner) return;
    newest.current += 1;
    const mine = newest.current;
    readList(bridge).then(
      (found) => {
        // A failed read keeps what is there; a later one wins.
        if (found && mine === newest.current)
          setHeld({ owner, conversations: found.map(listed) });
      },
      (error) => console.warn("could not read the chats", error),
    );
  }, [bridge, owner]);
  useEffect(() => {
    // The titles of the person before go, also from memory.
    setHeld((before) =>
      before.owner === owner ? before : { owner: undefined, conversations: [] },
    );
    reload();
    const stops = [
      bridge.on("session.welcome", reload),
      bridge.on("conversations.entered", reload),
      bridge.on("voice.closed", reload),
    ];
    return () => {
      newest.current += 1;
      for (const stop of stops) stop();
    };
  }, [bridge, owner, reload]);
  // Nothing of the person before, not even for one drawing.
  const known = owner !== undefined && held.owner === owner;
  return { conversations: known ? held.conversations : [], known, reload };
}

/** Where words go: to this assistant, in this conversation. None: as it goes on. */
export type WordsInto = {
  assistant?: string;
  conversation?: ChosenConversation;
};

/**
 * What became of words that did not go into their conversation. `refused`: the
 * first words of their new conversation were, so these never went. `unsure`: the
 * connection was lost before home said that it has them.
 */
export type NotSent = (why: "refused" | "unsure") => void;

/**
 * Sends words once it is known which conversation they go into. `send` gives the
 * id of its message.
 */
export type SendInto = (
  send: (into: WordsInto) => MessageId,
  notSent?: NotSent,
) => void;

/** What the sender of words hears of them. */
export type WordsReport = {
  /** They went out, as this message. Home may still refuse it. */
  onSent: (id: MessageId) => void;
  notSent: NotSent;
};

/** Words go into the conversation that goes on. */
export const intoTheOneThatGoesOn: SendInto = (send) => {
  send({});
};

type HeldWords = {
  send: Parameters<SendInto>[0];
  notSent?: NotSent;
};

/**
 * The chat that words go into. It stays the same one when the person opens
 * another meanwhile, so words that wait for it go nowhere else.
 */
type Target = {
  assistantId: string;
  canGoOn: boolean;
  /** Absent for a new one until home says which it became. */
  conversationId?: string;
  /** Behind the first words of a new one, whose conversation is not known yet. */
  waiting?: HeldWords[];
};

/**
 * The chat a person opened from the list, or a new one. None: the thread shows
 * what goes on at this device, and words go there. Without an `owner` no new one
 * is started: a household device has no chats to choose from.
 */
export function useOpenedConversation(
  bridge: Bridge,
  owner: string | undefined,
): {
  opened: OpenedConversation | undefined;
  open: (conversation: ListedConversation) => void;
  startNew: (assistantId: string) => void;
  leave: () => void;
  sendInto: SendInto;
} {
  const [opened, setOpened] = useState<OpenedConversation>();
  const target = useRef<Target>(undefined);
  // The words that home did not answer yet, by the id of their message.
  const onTheirWay = useRef(
    new Map<MessageId, { of: Target; notSent?: NotSent }>(),
  );

  /** Shows this about the chat, when it is still the open one. */
  const show = useCallback(
    (of: Target, change: Partial<OpenedConversation>) => {
      if (target.current !== of) return;
      setOpened((current) => ({
        keptLines: current?.keptLines ?? [],
        ...change,
        assistantId: of.assistantId,
        conversationId: of.conversationId,
        canGoOn: of.canGoOn && change.problem !== "gone",
      }));
    },
    [],
  );
  const newestRead = useRef(0);
  const read = useCallback(
    (of: Target) => {
      if (of.conversationId === undefined) return;
      newestRead.current += 1;
      const mine = newestRead.current;
      // One that fails late says nothing about a chat that was read since.
      const tell = (change: Partial<OpenedConversation>) => {
        if (mine === newestRead.current) show(of, change);
      };
      inTime(readLines(bridge, of.conversationId)).then(
        (found) =>
          tell(found === "gone" ? { problem: "gone" } : { keptLines: found }),
        (error) => {
          console.warn("could not read a chat", error);
          tell({ problem: "not_read" });
        },
      );
    },
    [bridge, show],
  );

  const leave = useCallback(() => {
    target.current = undefined;
    setOpened(undefined);
  }, []);
  // Another person, or nobody any more: it is not theirs. The first one may be
  // known only after a chat was opened.
  const ownerBefore = useRef(owner);
  useEffect(() => {
    const before = ownerBefore.current;
    ownerBefore.current = owner;
    if (before === undefined || before === owner) return;
    onTheirWay.current.clear();
    leave();
  }, [owner, leave]);

  const begin = useCallback((next: Target) => {
    target.current = next;
    const { assistantId, conversationId, canGoOn } = next;
    setOpened({ assistantId, conversationId, canGoOn, keptLines: [] });
  }, []);
  const open = useCallback(
    ({ conversationId, assistantId, canGoOn }: ListedConversation) => {
      const next: Target = { conversationId, assistantId, canGoOn };
      begin(next);
      read(next);
    },
    [begin, read],
  );
  const startNew = useCallback(
    (assistantId: string) => {
      if (owner !== undefined) begin({ assistantId, canGoOn: true });
    },
    [begin, owner],
  );

  const sendTo = useCallback((of: Target, words: HeldWords) => {
    const { assistantId: assistant, conversationId } = of;
    if (conversationId === undefined && of.waiting) {
      of.waiting.push(words);
      return;
    }
    if (conversationId === undefined) of.waiting = [];
    const id = words.send({
      assistant,
      conversation:
        conversationId === undefined
          ? { choice: "new" }
          : { choice: "kept", conversation_id: conversationId },
    });
    onTheirWay.current.set(id, { of, notSent: words.notSent });
  }, []);
  const sendInto = useCallback<SendInto>(
    (send, notSent) => {
      if (target.current) sendTo(target.current, { send, notSent });
      else send({});
    },
    [sendTo],
  );

  useEffect(() => {
    const sent = onTheirWay.current;
    /** Home answered these words. Gives their chat, and what waited behind them. */
    const answered = (re: MessageId | undefined) => {
      const words = re === undefined ? undefined : sent.get(re);
      if (re === undefined || !words) return undefined;
      sent.delete(re);
      const { of } = words;
      const wasNew = of.conversationId === undefined;
      const behind = (wasNew && of.waiting) || [];
      if (wasNew) of.waiting = undefined;
      return { of, behind, wasNew };
    };
    const refused = (re: MessageId | undefined) => {
      const answer = answered(re);
      if (!answer) return;
      for (const { notSent } of answer.behind) notSent?.("refused");
      // It may be gone, or only to read from now on.
      if (!answer.wasNew && target.current === answer.of) read(answer.of);
    };
    // No answer comes any more to what went out before. It may have arrived, so
    // it is not sent again: that would make the chat, or the words, twice.
    const connectionLost = () => {
      const before = [...sent.values()];
      sent.clear();
      for (const { of, notSent } of before) {
        const behind = of.waiting ?? [];
        of.waiting = undefined;
        notSent?.("unsure");
        for (const words of behind) words.notSent?.("unsure");
      }
    };
    const stops = [
      bridge.on("conversations.entered", (body, { re }) => {
        const answer = answered(re);
        if (answer) {
          const { of, behind } = answer;
          of.conversationId = body.conversation_id;
          show(of, {});
          for (const words of behind) sendTo(of, words);
        }
        // It may have gone on elsewhere since it was read.
        const open = target.current;
        if (open && open.conversationId === body.conversation_id) read(open);
      }),
      bridge.on("permission.denied", (_, { re }) => refused(re)),
      bridge.on("email.turn_busy", (_, { re }) => refused(re)),
      bridge.on("email.email", (body, { re }) => {
        if (!body.email) refused(re);
      }),
      bridge.on("session.connect_failed", connectionLost),
      bridge.on("session.welcome", (body) => {
        if (!body.device) return;
        connectionLost();
        if (target.current) read(target.current);
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, read, show, sendTo]);

  return { opened, open, startNew, leave, sendInto };
}

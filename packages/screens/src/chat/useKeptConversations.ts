import type {
  Bridge,
  ChosenConversation,
  ConversationLine,
  ConversationSummary as KeptSummary,
} from "@heem/bridge";
import { useCallback, useEffect, useRef, useState } from "react";
import type { ConversationSummary } from "./ChatScreen";
import type { OpenedConversation } from "./openedConversation";

/** The most pages read at once: 150 conversations, and 500 lines of one. */
const listPages = 5;
const linePages = 10;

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

async function readLines(
  bridge: Bridge,
  conversation_id: string,
): Promise<ConversationLine[] | undefined> {
  let all: ConversationLine[] = [];
  for (let page = 0; page < linePages; page += 1) {
    const answer = await bridge.request("conversations.read", {
      conversation_id,
      before_line: all[0]?.line,
    });
    if (answer.type !== "conversations.lines") return undefined;
    const { lines, has_more } = answer.body as {
      lines: ConversationLine[];
      has_more: boolean;
    };
    all = [...lines, ...all];
    if (!has_more || lines.length === 0) break;
  }
  return all;
}

/**
 * The person's own chats, newest first, read again when one ends or gets words.
 * `owner`: the person, on a device of their own. None: no list.
 */
export function useConversationList(
  bridge: Bridge,
  owner: string | undefined,
): { conversations: ListedConversation[]; reload: () => void } {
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
  }, [bridge, reload]);
  // Nothing of the person before.
  return {
    conversations: owner && held.owner === owner ? held.conversations : [],
    reload,
  };
}

/** Sends words once it is known which conversation they go into. */
export type SendInto = (
  send: (conversation: ChosenConversation | undefined) => void,
) => void;

/**
 * The chat a person opened from the list, or a new one. None: the thread shows
 * what goes on at this device, and words go there.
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
  const now = useRef<OpenedConversation>(undefined);
  // The words that wait until the new conversation of the first ones is known.
  const waiting = useRef<Parameters<SendInto>[0][] | undefined>(undefined);
  const change = useCallback((next: OpenedConversation | undefined) => {
    now.current = next;
    setOpened(next);
  }, []);

  const leave = useCallback(() => {
    waiting.current = undefined;
    change(undefined);
  }, [change]);
  // Another person, or nobody any more: it is not theirs. The first one may be
  // known only after a chat was opened.
  const ownerBefore = useRef(owner);
  useEffect(() => {
    const before = ownerBefore.current;
    ownerBefore.current = owner;
    if (before !== undefined && before !== owner) leave();
  }, [owner, leave]);

  const open = useCallback(
    ({ conversationId, assistantId, canGoOn }: ListedConversation) => {
      waiting.current = undefined;
      change({ conversationId, assistantId, canGoOn, keptLines: [] });
      readLines(bridge, conversationId).then(
        (keptLines) => {
          if (now.current?.conversationId !== conversationId) return;
          // It is not there any more.
          if (!keptLines) leave();
          else change({ ...now.current, keptLines });
        },
        (error) => console.warn("could not read a chat", error),
      );
    },
    [bridge, change, leave],
  );

  const startNew = useCallback(
    (assistantId: string) => {
      waiting.current = undefined;
      change({ assistantId, canGoOn: true, keptLines: [] });
    },
    [change],
  );

  const sendInto = useCallback<SendInto>((send) => {
    const current = now.current;
    if (!current) send(undefined);
    else if (current.conversationId !== undefined)
      send({ choice: "kept", conversation_id: current.conversationId });
    else if (waiting.current) waiting.current.push(send);
    else {
      waiting.current = [];
      send({ choice: "new" });
    }
  }, []);

  useEffect(() => {
    const flush = () => {
      const held = waiting.current ?? [];
      waiting.current = undefined;
      for (const send of held) sendInto(send);
    };
    const stops = [
      bridge.on("conversations.entered", (body) => {
        const current = now.current;
        if (
          !current ||
          current.conversationId !== undefined ||
          current.assistantId !== body.assistant
        )
          return;
        change({ ...current, conversationId: body.conversation_id });
        flush();
      }),
      // The first words may not have arrived: the next ones start it.
      bridge.on("session.welcome", flush),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, change, sendInto]);

  return { opened, open, startNew, leave, sendInto };
}

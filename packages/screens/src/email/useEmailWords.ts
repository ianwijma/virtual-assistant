import type { AboutEmail, Bridge, EmailReference } from "@heem/bridge";
import { useCallback, useEffect, useRef, useState } from "react";
import type { SendInto } from "../chat/useKeptConversations";
import { emailKey } from "./useEmail";

/** The email the next words in Chat are about, as the row above the bar names it. */
export type WordsAbout = {
  about: AboutEmail;
  from: string;
  subject: string;
};

/** The words when the server says that the email is gone. */
export const goneNotice = "That email is no longer kept.";
/** The words when too many turns already wait. */
export const busyNotice = "Too much is waiting. Try again in a moment.";

/** The chat bar of one assistant. */
type Bar = { draft: string; about?: WordsAbout };
const emptyBar: Bar = { draft: "" };

/** Words the server did not take, waiting for an empty bar. */
type Returned = { assistantId: string; words: string; about?: WordsAbout };

type Sent = {
  assistantId: string;
  words?: string;
  about?: WordsAbout;
  /** Set for a Summarise press. */
  summaryKey?: string;
};

/**
 * What Chat does with an email: Summarise, and the words after Reply or Ask a
 * question. Each assistant has its own bar. Words that the server did not take
 * come back into their assistant's bar once it is empty, with their email, so
 * they are never mixed with newer words.
 */
export function useEmailWords(
  bridge: Bridge,
  assistantId: string,
  sendPlain: (text: string) => void,
  /** Names the conversation that the words go into. */
  sendInto: SendInto = (send) => send(undefined),
) {
  const [bars, setBars] = useState<Record<string, Bar>>({});
  const [returned, setReturned] = useState<Returned[]>([]);
  const [notice, setNotice] = useState<string>();
  // What was sent about an email, by message id: it may be refused.
  const sent = useRef(new Map<number, Sent>());
  // The Summarise presses that are on their way.
  const summarising = useRef(new Set<string>());
  const bar = bars[assistantId] ?? emptyBar;

  const change = useCallback(
    (next: Partial<Bar>) =>
      setBars((all) => ({
        ...all,
        [assistantId]: { ...(all[assistantId] ?? emptyBar), ...next },
      })),
    [assistantId],
  );

  // A notice belongs to the assistant it was shown for.
  useEffect(() => setNotice(undefined), [assistantId]);

  useEffect(() => {
    if (bar.draft !== "") return;
    // Words about another email wait until this one's row is gone.
    const next = returned.find(
      (entry) =>
        entry.assistantId === assistantId &&
        (!bar.about ||
          (entry.about !== undefined &&
            emailKey(entry.about.about.email) ===
              emailKey(bar.about.about.email))),
    );
    if (!next) return;
    change({ draft: next.words, about: bar.about ?? next.about });
    setReturned((all) => all.filter((entry) => entry !== next));
  }, [bar, returned, assistantId, change]);

  useEffect(() => {
    const refused = (re: number | undefined, busy: boolean) => {
      const message = re === undefined ? undefined : sent.current.get(re);
      if (re === undefined || !message) return;
      sent.current.delete(re);
      const { assistantId: asked, words, about, summaryKey } = message;
      if (summaryKey) summarising.current.delete(summaryKey);
      if (words !== undefined) {
        setReturned((all) => [
          ...all,
          // A gone email cannot be spoken about any more.
          { assistantId: asked, words, about: busy ? about : undefined },
        ]);
      }
      setNotice(busy ? busyNotice : goneNotice);
    };
    // The session that held the presses is gone.
    const lost = () => summarising.current.clear();
    const stops = [
      bridge.on("email.email", (body, envelope) => {
        if (!body.email) refused(envelope.re, false);
      }),
      bridge.on("email.turn_busy", (_, envelope) => refused(envelope.re, true)),
      // The summary's own turn starts: not the end of an earlier one.
      bridge.on("email.summary_started", (_, envelope) => {
        const re = envelope.re;
        const key =
          re === undefined ? undefined : sent.current.get(re)?.summaryKey;
        if (re === undefined || !key) return;
        sent.current.delete(re);
        summarising.current.delete(key);
      }),
      bridge.on("session.welcome", lost),
      bridge.on("session.connect_failed", lost),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  const start = useCallback(
    (next: WordsAbout) => {
      change({ about: next });
      setNotice(undefined);
    },
    [change],
  );
  const drop = useCallback(() => change({ about: undefined }), [change]);
  const setDraft = useCallback((draft: string) => change({ draft }), [change]);

  const send = (text: string) => {
    setNotice(undefined);
    const { about } = bar;
    if (!about) {
      sendPlain(text);
      return;
    }
    sendInto((chosen) => {
      const id = bridge.send("voice.typed", {
        assistant: assistantId,
        text,
        about_email: about.about,
        ...(chosen && { conversation: chosen }),
      });
      sent.current.set(id, { assistantId, words: text, about });
    });
    change({ about: undefined });
  };

  const summarise = useCallback(
    (email: EmailReference) => {
      setNotice(undefined);
      const summaryKey = `${assistantId} ${emailKey(email)}`;
      if (summarising.current.has(summaryKey)) return;
      summarising.current.add(summaryKey);
      const id = bridge.send("email.summarise", {
        assistant: assistantId,
        email,
      });
      sent.current.set(id, { assistantId, summaryKey });
    },
    [bridge, assistantId],
  );

  return {
    about: bar.about,
    draft: bar.draft,
    setDraft,
    notice,
    start,
    drop,
    send,
    summarise,
  };
}

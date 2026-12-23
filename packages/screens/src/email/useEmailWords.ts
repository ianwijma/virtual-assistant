import type { AboutEmail, Bridge, EmailReference } from "@heem/bridge";
import { useCallback, useEffect, useRef, useState } from "react";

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

/**
 * What Chat does with an email: Summarise, and the words after Reply or Ask a
 * question. Words that the server did not take come back into the chat bar.
 */
export function useEmailWords(
  bridge: Bridge,
  assistantId: string,
  sendPlain: (text: string) => void,
) {
  const [about, setAbout] = useState<WordsAbout>();
  const [draft, setDraft] = useState("");
  const [notice, setNotice] = useState<string>();
  // What was sent about an email, by message id: it may be refused.
  const sent = useRef(
    new Map<number, { words?: string; about?: WordsAbout }>(),
  );

  // Another assistant was not asked about this email.
  useEffect(() => {
    setAbout(undefined);
    setNotice(undefined);
  }, [assistantId]);

  useEffect(() => {
    const refused = (re: number | undefined, busy: boolean) => {
      const message = re === undefined ? undefined : sent.current.get(re);
      if (re === undefined || !message) return;
      sent.current.delete(re);
      const { words } = message;
      if (words !== undefined) {
        setDraft((typed) => (typed ? `${words}\n${typed}` : words));
      }
      if (busy) setAbout(message.about);
      setNotice(busy ? busyNotice : goneNotice);
    };
    const stops = [
      bridge.on("email.email", (body, envelope) => {
        if (!body.email) refused(envelope.re, false);
      }),
      bridge.on("email.turn_busy", (_, envelope) => refused(envelope.re, true)),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  const start = useCallback((next: WordsAbout) => {
    setAbout(next);
    setNotice(undefined);
  }, []);
  const drop = useCallback(() => setAbout(undefined), []);

  const send = (text: string) => {
    setNotice(undefined);
    if (!about) {
      sendPlain(text);
      return;
    }
    const id = bridge.send("voice.typed", {
      assistant: assistantId,
      text,
      about_email: about.about,
    });
    sent.current.set(id, { words: text, about });
    setAbout(undefined);
  };

  const summarise = useCallback(
    (email: EmailReference) => {
      setNotice(undefined);
      const id = bridge.send("email.summarise", {
        assistant: assistantId,
        email,
      });
      sent.current.set(id, {});
    },
    [bridge, assistantId],
  );

  return { about, draft, setDraft, notice, start, drop, send, summarise };
}

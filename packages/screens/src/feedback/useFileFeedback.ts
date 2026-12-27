import type {
  Bridge,
  DeviceForm,
  FeedbackKind,
  FeedbackOutcome,
} from "@heem/bridge";
import { useCallback, useRef, useState } from "react";
import type { ReportFailure } from "./ReportForm";

/** Longer than the core waits for home. */
const ANSWER_WAIT_MS = 20_000;

export type ReportDraft = {
  words: string;
  sending?: boolean;
  failure?: ReportFailure;
};

type Drafts = Record<FeedbackKind, ReportDraft>;

const noDrafts: Drafts = {
  bug_report: { words: "" },
  suggestion: { words: "" },
};

async function ask(
  bridge: Bridge,
  deviceForm: DeviceForm,
  kind: FeedbackKind,
  words: string,
  key: string,
  replacedKey: string | undefined,
): Promise<FeedbackOutcome> {
  let timer: number | undefined;
  try {
    const answer = await Promise.race([
      bridge.request("device_copy.feedback_file", {
        device_report_key: key,
        kind,
        words,
        device_form: deviceForm,
        replaces_device_report_key: replacedKey,
      }),
      new Promise<undefined>((resolve) => {
        timer = window.setTimeout(resolve, ANSWER_WAIT_MS);
      }),
    ]);
    if (answer?.type !== "device_copy.feedback_outcome") {
      return { type: "not_sent" };
    }
    return (answer.body as { outcome: FeedbackOutcome }).outcome;
  } catch {
    return { type: "not_sent" };
  } finally {
    clearTimeout(timer);
  }
}

/**
 * The words as the core keeps them (`cut_words`): trimmed as Rust trims, then
 * cut to 4,000 characters.
 */
function keptWords(words: string): string {
  const trimmed = words.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");
  return Array.from(trimmed).slice(0, 4000).join("");
}

/**
 * The words of each report, and sending them to the app's core. The same words
 * keep their report key, so that home keeps one report however often Send is
 * pressed; changed words get a new one.
 */
export function useFileFeedback(bridge: Bridge, deviceForm: DeviceForm) {
  const [drafts, setDrafts] = useState(noDrafts);
  /** The kind that was just sent. */
  const [sent, setSent] = useState<FeedbackKind>();
  const keys = useRef<
    Partial<Record<FeedbackKind, { words: string; key: string }>>
  >({});
  const busy = useRef(new Set<FeedbackKind>());
  // Goes up on a reset, so a late answer changes nothing.
  const round = useRef(0);
  // Goes up when the person leaves a page: the sent line and a refusal are only
  // for the visit that sent the report.
  const visit = useRef(0);
  // The key of the report home refused, as long as its draft is kept. The core
  // keeps that report, so a Send of changed words takes its place.
  const refused = useRef<Partial<Record<FeedbackKind, string>>>({});

  const change = useCallback((kind: FeedbackKind, draft: ReportDraft) => {
    // Emptied: what is written next is another report.
    if (!draft.words.trim()) delete refused.current[kind];
    setDrafts((before) => ({ ...before, [kind]: draft }));
  }, []);

  /** True when the report left and the page that sent it still shows. */
  const send = useCallback(
    async (kind: FeedbackKind, words: string): Promise<boolean> => {
      if (busy.current.has(kind) || !words.trim()) return false;
      let kept = keys.current[kind];
      const same = keptWords(words);
      if (kept?.words !== same) {
        kept = { words: same, key: crypto.randomUUID() };
        keys.current[kind] = kept;
      }
      busy.current.add(kind);
      const started = round.current;
      const sentFrom = visit.current;
      setSent(undefined);
      change(kind, { words, sending: true });
      const refusedKey = refused.current[kind];
      const outcome = await ask(
        bridge,
        deviceForm,
        kind,
        words,
        kept.key,
        refusedKey === kept.key ? undefined : refusedKey,
      );
      if (started !== round.current) return false;
      busy.current.delete(kind);
      if (outcome.type === "sent" || outcome.type === "waiting") {
        delete keys.current[kind];
        delete refused.current[kind];
        // The accepted words go; words changed since stay.
        setDrafts((before) =>
          before[kind].words === words
            ? { ...before, [kind]: { words: "" } }
            : before,
        );
        // A form opened again is left alone, and gets no line.
        if (sentFrom !== visit.current) return false;
        // A report that waits shows no line; its row says so.
        if (outcome.type === "sent") setSent(kind);
        return true;
      }
      if (outcome.type !== "refused") {
        change(kind, { words, failure: "unreachable" });
        return false;
      }
      // A page that was left shows nothing. The core keeps its report, so the
      // words go from the form; words changed since stay.
      if (sentFrom !== visit.current) {
        delete keys.current[kind];
        delete refused.current[kind];
        setDrafts((before) => ({
          ...before,
          [kind]: {
            words: before[kind].words === words ? "" : before[kind].words,
          },
        }));
        return false;
      }
      refused.current[kind] = kept.key;
      change(kind, { words, failure: "refused" });
      return false;
    },
    [bridge, deviceForm, change],
  );

  /** A page is left or another one shows. */
  const clearSent = useCallback(() => {
    visit.current += 1;
    setSent(undefined);
  }, []);

  /** The page of a report is gone, however it was left. */
  const leavePage = useCallback(() => {
    visit.current += 1;
  }, []);

  /** Forget everything: the person left the settings. */
  const reset = useCallback(() => {
    round.current += 1;
    keys.current = {};
    busy.current.clear();
    refused.current = {};
    setDrafts(noDrafts);
    setSent(undefined);
  }, []);

  return { drafts, sent, change, send, clearSent, reset, leavePage };
}

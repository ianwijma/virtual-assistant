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
): Promise<FeedbackOutcome> {
  let timer: number | undefined;
  try {
    const answer = await Promise.race([
      bridge.request("device_copy.feedback_file", {
        device_report_key: key,
        kind,
        words,
        device_form: deviceForm,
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
  /** The report key of each kind that is being sent. */
  const busy = useRef(new Map<FeedbackKind, string>());
  // Goes up on a reset, so a late answer changes nothing.
  const round = useRef(0);
  // Goes up when the person leaves a page: the sent line is only for the
  // visit that sent the report.
  const visit = useRef(0);

  const change = useCallback((kind: FeedbackKind, draft: ReportDraft) => {
    setDrafts((before) => ({ ...before, [kind]: draft }));
  }, []);

  /** True when the report left and the page that sent it still shows. */
  const send = useCallback(
    async (kind: FeedbackKind, words: string): Promise<boolean> => {
      if (busy.current.has(kind) || !words.trim()) return false;
      let kept = keys.current[kind];
      if (kept?.words !== words) {
        kept = { words, key: crypto.randomUUID() };
        keys.current[kind] = kept;
      }
      busy.current.set(kind, kept.key);
      const started = round.current;
      const sentFrom = visit.current;
      setSent(undefined);
      change(kind, { words, sending: true });
      const outcome = await ask(bridge, deviceForm, kind, words, kept.key);
      if (started !== round.current) return false;
      busy.current.delete(kind);
      if (outcome.type === "sent" || outcome.type === "waiting") {
        delete keys.current[kind];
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
      change(kind, {
        words,
        failure: outcome.type === "refused" ? "refused" : "unreachable",
      });
      return false;
    },
    [bridge, deviceForm, change],
  );

  /** A page is left or another one shows. */
  const clearSent = useCallback(() => {
    visit.current += 1;
    setSent(undefined);
  }, []);

  /**
   * The page of a report that is being sent is left: nobody listens any more,
   * so the core keeps it until home has it, also when home refuses it.
   */
  const giveUp = useCallback(
    (kind: FeedbackKind) => {
      const key = busy.current.get(kind);
      if (key) {
        bridge.send("device_copy.feedback_give_up", { device_report_key: key });
      }
    },
    [bridge],
  );

  /** Forget everything: the person left the settings. */
  const reset = useCallback(() => {
    for (const kind of busy.current.keys()) giveUp(kind);
    round.current += 1;
    keys.current = {};
    busy.current.clear();
    setDrafts(noDrafts);
    setSent(undefined);
  }, [giveUp]);

  return { drafts, sent, change, send, clearSent, reset, giveUp };
}

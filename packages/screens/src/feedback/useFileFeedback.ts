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
  /** Each the base64 of a JPEG. */
  pictures: readonly string[];
  sending?: boolean;
  failure?: ReportFailure;
};

type Drafts = Record<FeedbackKind, ReportDraft>;

const empty: ReportDraft = { words: "", pictures: [] };
const noDrafts: Drafts = { bug_report: empty, suggestion: empty };

async function ask(
  bridge: Bridge,
  deviceForm: DeviceForm,
  kind: FeedbackKind,
  { words, pictures }: ReportDraft,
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
        pictures_base64: [...pictures],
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

/** Whether two drafts are the same report to home. */
const isSame = (one: ReportDraft, other: ReportDraft) =>
  keptWords(one.words) === keptWords(other.words) &&
  one.pictures.length === other.pictures.length &&
  one.pictures.every((picture, index) => picture === other.pictures[index]);

/**
 * The words and pictures of each report, and sending them to the app's core. The
 * same ones keep their report key, so that home keeps one report however often
 * Send is pressed; changed ones get a new one.
 */
export function useFileFeedback(bridge: Bridge, deviceForm: DeviceForm) {
  const [drafts, setDrafts] = useState(noDrafts);
  /** The kind that was just sent. */
  const [sent, setSent] = useState<FeedbackKind>();
  const keys = useRef<
    Partial<Record<FeedbackKind, { draft: ReportDraft; key: string }>>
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
    async (kind: FeedbackKind, draft: ReportDraft): Promise<boolean> => {
      const { words, pictures } = draft;
      if (busy.current.has(kind) || !words.trim()) return false;
      let kept = keys.current[kind];
      if (!kept || !isSame(kept.draft, draft)) {
        kept = { draft, key: crypto.randomUUID() };
        keys.current[kind] = kept;
      }
      busy.current.add(kind);
      const started = round.current;
      const sentFrom = visit.current;
      setSent(undefined);
      change(kind, { words, pictures, sending: true });
      const refusedKey = refused.current[kind];
      const outcome = await ask(
        bridge,
        deviceForm,
        kind,
        draft,
        kept.key,
        refusedKey === kept.key ? undefined : refusedKey,
      );
      if (started !== round.current) return false;
      busy.current.delete(kind);
      if (outcome.type === "sent" || outcome.type === "waiting") {
        delete keys.current[kind];
        delete refused.current[kind];
        // What was accepted goes; what was changed since stays.
        setDrafts((before) =>
          isSame(before[kind], draft) ? { ...before, [kind]: empty } : before,
        );
        // A form opened again is left alone, and gets no line.
        if (sentFrom !== visit.current) return false;
        // A report that waits shows no line; its row says so.
        if (outcome.type === "sent") setSent(kind);
        return true;
      }
      if (outcome.type !== "refused") {
        change(kind, { words, pictures, failure: "unreachable" });
        return false;
      }
      // A page that was left shows nothing. The core keeps its report, so the
      // draft goes from the form; what was changed since stays.
      if (sentFrom !== visit.current) {
        delete keys.current[kind];
        delete refused.current[kind];
        setDrafts((before) => ({
          ...before,
          [kind]: isSame(before[kind], draft)
            ? empty
            : { words: before[kind].words, pictures: before[kind].pictures },
        }));
        return false;
      }
      refused.current[kind] = kept.key;
      change(kind, { words, pictures, failure: "refused" });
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

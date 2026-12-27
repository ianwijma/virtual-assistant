import type { Bridge, Messages } from "@heem/bridge";
import { changedNames, NoteError } from "@heem/ui";
import { useEffect, useRef, useState } from "react";

/** How long a form waits for the core's answer before it says so. */
export const SAVE_WAIT_MS = 4000;

/** Sends a write to the core's copy. True once the core says it is saved. */
export async function requestSave(
  bridge: Bridge,
  type: keyof Messages,
  body: unknown,
): Promise<boolean> {
  try {
    const reply = await bridge.request(type, body as never);
    return (reply.body as { saved?: boolean } | undefined)?.saved === true;
  } catch {
    return false;
  }
}

/** What a form holds, each value under its field's label. */
type FormValues = Readonly<Record<string, unknown>>;

/**
 * The save of a form sheet: the sheet closes only once the core says that it
 * is saved. Refused, or without an answer for a while, it stays open with what
 * was typed and says so. A late yes still counts, so while one save has no
 * answer no second one is sent: that could make a second timer or list.
 */
export function useFormSave({
  open,
  onClose,
  before,
  form,
  makesNew = false,
}: {
  open: boolean;
  onClose: () => void;
  /** What the form opened with. */
  before: FormValues;
  form: FormValues;
  /** Each save makes a new one, such as a timer. */
  makesNew?: boolean;
}) {
  const [state, setState] = useState<"running" | "failed">();
  const [line, setLine] = useState("");
  // What was saved while the form went on: what is unsaved counts from there.
  const [saved, setSaved] = useState<FormValues>();
  const latest = useRef({ form, onClose });
  latest.current = { form, onClose };
  // The save that has no answer yet. An opening or closing lets go of it.
  const unanswered = useRef<object>(undefined);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => {
    if (open) {
      setState(undefined);
      setLine("");
      setSaved(undefined);
    }
    return () => {
      unanswered.current = undefined;
      clearTimeout(timer.current);
    };
  }, [open]);

  const fail = (words: string) => {
    setState("failed");
    setLine(words);
  };
  const run = (save: () => Promise<boolean>) => {
    if (state === "running") return;
    setState("running");
    setLine("");
    timer.current = setTimeout(
      () => fail("No answer yet. What you typed is still here."),
      SAVE_WAIT_MS,
    );
    // The first one may still go through: wait for that one again.
    if (unanswered.current) return;
    const mine = {};
    unanswered.current = mine;
    const sent = form;
    void save().then((isSaved) => {
      if (unanswered.current !== mine) return;
      unanswered.current = undefined;
      clearTimeout(timer.current);
      if (!isSaved) {
        fail("This was not saved. What you typed is still here.");
      } else if (changedNames(sent, latest.current.form).length > 0) {
        setSaved(sent);
        fail(
          makesNew
            ? "This was saved without your last change. Saving again makes another one."
            : "This was saved without your last change.",
        );
      } else {
        setState(undefined);
        latest.current.onClose();
      }
    });
  };
  return {
    run,
    /** For the `unsaved` of the sheet. */
    unsaved: changedNames(saved ?? before, form),
    /** For the `save` of the sheet. */
    state,
    /** For the `waiting` of its button. */
    waiting: state === "running",
    notice: line ? <NoteError>{line}</NoteError> : null,
  };
}

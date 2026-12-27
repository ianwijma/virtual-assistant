import type { Bridge, Messages } from "@heem/bridge";
import { NoteError } from "@heem/ui";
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

/**
 * The save of a form sheet: the sheet closes only once the core says that it
 * is saved. Refused, or without an answer for a while, it stays open with what
 * was typed and says so. An answer that comes late still closes it, unless the
 * form was changed since.
 */
export function useFormSave({
  open,
  onClose,
  form,
}: {
  open: boolean;
  onClose: () => void;
  /** All that the form holds. */
  form: unknown;
}) {
  const [state, setState] = useState<"running" | "failed">();
  const [line, setLine] = useState("");
  const now = JSON.stringify(form);
  const latest = useRef({ now, onClose });
  latest.current = { now, onClose };
  // Goes up at each save, opening and closing: an older answer is dropped.
  const turn = useRef(0);
  useEffect(() => {
    if (open) {
      setState(undefined);
      setLine("");
    }
    return () => {
      turn.current += 1;
    };
  }, [open]);

  const run = (save: () => Promise<boolean>) => {
    if (state === "running") return;
    turn.current += 1;
    const mine = turn.current;
    const sent = now;
    const fail = (words: string) => {
      if (mine !== turn.current) return;
      setState("failed");
      setLine(words);
    };
    setState("running");
    setLine("");
    const timer = setTimeout(
      () => fail("No answer yet. What you typed is still here."),
      SAVE_WAIT_MS,
    );
    void save().then((saved) => {
      clearTimeout(timer);
      if (!saved) {
        fail("This was not saved. What you typed is still here.");
      } else if (latest.current.now !== sent) {
        fail("This was saved without your last change.");
      } else if (mine === turn.current) {
        setState(undefined);
        latest.current.onClose();
      }
    });
  };
  return {
    run,
    /** For the `save` of the sheet. */
    state,
    /** For the `waiting` of its button. */
    waiting: state === "running",
    notice: line ? <NoteError>{line}</NoteError> : null,
  };
}

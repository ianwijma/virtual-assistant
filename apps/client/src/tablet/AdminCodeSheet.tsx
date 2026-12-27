import { Button, Code, FieldMessage, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { adminWords } from "./adminWords";

/**
 * A line that says why not, or what to do once the code is accepted. With
 * `codeUsed` the code was right and is used up: the sheet asks for a new one.
 */
export type CodeOutcome =
  | { problem: string; codeUsed?: boolean }
  | { accept: () => void };

/**
 * The sheet in which an admin confirms: "Send code" has a six-digit code mailed
 * to every admin of the household, and one of them enters it in six boxes. An
 * accepted code closes the sheet and then runs `accept`. Fills its positioned
 * parent, as a sheet layer does.
 */
export function AdminCodeSheet({
  open,
  title,
  note,
  confirmLabel,
  requestCode,
  checkCode,
  onClose,
  className,
}: {
  /** For the sheet layer. */
  className?: string;
  open: boolean;
  title: string;
  /** Why the sheet asks, above the first step. */
  note?: string;
  confirmLabel: string;
  /** Nothing when a code was asked for, else why not. */
  requestCode: () => Promise<string | undefined>;
  checkCode: (code: string) => Promise<CodeOutcome>;
  onClose: () => void;
}) {
  const [sent, setSent] = useState(false);
  const [code, setCode] = useState("");
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);
  // Goes up at each close: an answer that comes after it is dropped.
  const visit = useRef(0);

  // The sheet layer focuses "Send code" at opening. A press that did not work
  // took the focus away, so it goes back there.
  const sendButton = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (problem && !sent && !busy) sendButton.current?.focus();
  }, [problem, sent, busy]);

  const close = () => {
    visit.current += 1;
    setSent(false);
    setCode("");
    setProblem("");
    setBusy(false);
    onClose();
  };
  const sendCode = async () => {
    const asked = visit.current;
    setBusy(true);
    // The same line after another try is announced again.
    setProblem("");
    const refusal = await requestCode();
    if (asked !== visit.current) return;
    setBusy(false);
    setSent(refusal === undefined);
    setProblem(refusal ?? "");
  };
  const submit = async () => {
    const asked = visit.current;
    setBusy(true);
    const outcome = await checkCode(code);
    if (asked !== visit.current) return;
    setBusy(false);
    if ("problem" in outcome) {
      setProblem(outcome.problem);
      if (outcome.codeUsed) {
        setSent(false);
        setCode("");
      }
      return;
    }
    close();
    outcome.accept();
  };

  return (
    <SheetLayer open={open} onDismiss={close} className={className}>
      <Sheet
        kind="leave"
        title={title}
        // A code is used once: there is nothing to save.
        unsaved={false}
        actions={
          <>
            {sent ? (
              <Button
                key="confirm"
                kind="primary"
                disabled={code.length < 6 || busy}
                onClick={submit}
              >
                {confirmLabel}
              </Button>
            ) : (
              <Button
                key="send"
                ref={sendButton}
                kind="primary"
                disabled={busy}
                onClick={sendCode}
              >
                Send code
              </Button>
            )}
            <Button onClick={close}>Cancel</Button>
          </>
        }
      >
        {sent ? (
          <>
            <div className="type-caption text-text-2">
              {adminWords.codeSent}
            </div>
            <Code
              // The step replaces the button that had the focus.
              autoFocus
              className="self-center"
              aria-label="An admin's code"
              value={code}
              onValueChange={(value) => {
                setCode(value);
                setProblem("");
              }}
              waiting={busy}
              error={problem !== ""}
              message={problem}
            />
          </>
        ) : (
          <>
            {note ? (
              <div className="type-caption text-text-2">{note}</div>
            ) : null}
            <div className="flex flex-col gap-1">
              <div className="type-caption text-text-2">
                {adminWords.mustConfirm}
              </div>
              {problem ? <FieldMessage>{problem}</FieldMessage> : null}
            </div>
          </>
        )}
      </Sheet>
    </SheetLayer>
  );
}

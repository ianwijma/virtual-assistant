import { Button, Code, Field, Sheet, SheetLayer } from "@heem/ui";
import { type ReactNode, useRef, useState } from "react";

/**
 * A line that says why not, or what to do once the code is accepted. With
 * `codeUsed` the code was right and is used up: the sheet asks for a new one.
 */
export type CodeOutcome =
  | { problem: string; codeUsed?: boolean }
  | { accept: () => void };

/**
 * The sheet in which an admin confirms: they enter their email address, a
 * six-digit code is mailed, and they enter it in six boxes. An accepted code
 * closes the sheet and then runs `accept`. Fills its positioned parent, as a
 * sheet layer does.
 */
export function AdminCodeSheet({
  open,
  title,
  note,
  confirmLabel,
  codeSentLine,
  requestCode,
  checkCode,
  onClose,
  className,
}: {
  /** For the sheet layer. */
  className?: string;
  open: boolean;
  title: string;
  /** Why the sheet asks, above the address step. */
  note?: string;
  confirmLabel: string;
  codeSentLine: (email: string) => ReactNode;
  /** Nothing when a code was asked for, else why not. */
  requestCode: (email: string) => Promise<string | undefined>;
  checkCode: (email: string, code: string) => Promise<CodeOutcome>;
  onClose: () => void;
}) {
  const [email, setEmail] = useState("");
  const [sent, setSent] = useState(false);
  const [code, setCode] = useState("");
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);
  // Goes up at each close: an answer that comes after it is dropped.
  const visit = useRef(0);

  const close = () => {
    visit.current += 1;
    setEmail("");
    setSent(false);
    setCode("");
    setProblem("");
    setBusy(false);
    onClose();
  };
  const sendCode = async () => {
    const asked = visit.current;
    setBusy(true);
    const refusal = await requestCode(email.trim());
    if (asked !== visit.current) return;
    setBusy(false);
    setSent(refusal === undefined);
    setProblem(refusal ?? "");
  };
  const submit = async () => {
    const asked = visit.current;
    setBusy(true);
    const outcome = await checkCode(email.trim(), code);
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
        actions={
          <>
            {sent ? (
              <Button
                kind="primary"
                disabled={code.length < 6 || busy}
                onClick={submit}
              >
                {confirmLabel}
              </Button>
            ) : (
              <Button
                kind="primary"
                disabled={!email.includes("@") || busy}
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
              {codeSentLine(email.trim())}
            </div>
            <Code
              className="self-center"
              aria-label="An admin's sign-in code"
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
            <div className="type-caption text-text-2">
              An admin must confirm. Enter an admin's email address and we send
              a code.
            </div>
            <Field
              label="Admin's email address"
              type="email"
              autoComplete="off"
              value={email}
              onValueChange={(value) => {
                setEmail(value);
                setProblem("");
              }}
              error={problem !== ""}
              message={problem}
            />
          </>
        )}
      </Sheet>
    </SheetLayer>
  );
}

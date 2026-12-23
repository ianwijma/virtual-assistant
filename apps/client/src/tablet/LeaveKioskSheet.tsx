import { Button, Code, Field, Sheet, SheetLayer } from "@heem/ui";
import { useState } from "react";
import { type AdminCodeCheck, adminCodeCheckMissing } from "./adminCodeCheck";

/**
 * The sheet that leaves kiosk mode: an admin enters their email address, the
 * server mails a six-digit code, and the admin enters it in six boxes.
 * `onLeave` runs when the check accepts the code. Fills its positioned parent,
 * as a sheet layer does.
 */
export function LeaveKioskSheet({
  open,
  check,
  onLeave,
  onClose,
}: {
  open: boolean;
  check: AdminCodeCheck;
  onLeave: () => void;
  onClose: () => void;
}) {
  const [email, setEmail] = useState("");
  const [sent, setSent] = useState(false);
  const [code, setCode] = useState("");
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);
  const missing = check === adminCodeCheckMissing;

  const close = () => {
    setEmail("");
    setSent(false);
    setCode("");
    setProblem("");
    onClose();
  };
  const sendCode = async () => {
    setBusy(true);
    try {
      if (await check.requestCode(email.trim())) {
        setSent(true);
        setProblem("");
      } else {
        setProblem(
          missing
            ? "The code cannot be checked yet."
            : "The code could not be sent.",
        );
      }
    } finally {
      setBusy(false);
    }
  };
  const submit = async () => {
    setBusy(true);
    try {
      if (await check.checkCode(email.trim(), code)) {
        close();
        onLeave();
      } else {
        setProblem(
          missing
            ? "The code cannot be checked yet."
            : "That is not an admin's code.",
        );
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <SheetLayer open={open} onDismiss={close}>
      <Sheet
        kind="leave"
        title="Leave kiosk mode"
        actions={
          <>
            {sent ? (
              <Button
                kind="primary"
                disabled={code.length < 6 || busy}
                onClick={submit}
              >
                Leave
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
              A code was sent to {email.trim()}. Enter it here.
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

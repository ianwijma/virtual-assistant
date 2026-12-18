import { Button, Code, Sheet, SheetLayer } from "@heem/ui";
import { useState } from "react";
import { type AdminCodeCheck, adminCodeCheckMissing } from "./adminCodeCheck";

/**
 * The sheet that leaves kiosk mode: an admin enters a sign-in code in six
 * boxes. `onLeave` runs when the check accepts the code. Fills its positioned
 * parent, as a sheet layer does.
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
  const [code, setCode] = useState("");
  const [problem, setProblem] = useState("");
  const [checking, setChecking] = useState(false);

  const close = () => {
    setCode("");
    setProblem("");
    onClose();
  };
  const submit = async () => {
    setChecking(true);
    try {
      if (await check(code)) {
        close();
        onLeave();
      } else {
        setProblem(
          check === adminCodeCheckMissing
            ? "The code cannot be checked yet."
            : "That is not an admin's code.",
        );
      }
    } finally {
      setChecking(false);
    }
  };

  return (
    <SheetLayer open={open} onDismiss={close}>
      <Sheet
        kind="leave"
        title="Leave kiosk mode"
        actions={
          <>
            <Button
              kind="primary"
              disabled={code.length < 6 || checking}
              onClick={submit}
            >
              Leave
            </Button>
            <Button onClick={close}>Cancel</Button>
          </>
        }
      >
        <div className="type-caption text-text-2">
          An admin must confirm. Enter an admin's sign-in code.
        </div>
        <Code
          className="self-center"
          aria-label="An admin's sign-in code"
          value={code}
          onValueChange={(value) => {
            setCode(value);
            setProblem("");
          }}
          waiting={checking}
          error={problem !== ""}
          message={problem}
        />
      </Sheet>
    </SheetLayer>
  );
}

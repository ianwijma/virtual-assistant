import { AdminCodeSheet } from "./AdminCodeSheet";
import { type AdminCodeCheck, adminCodeCheckMissing } from "./adminCodeCheck";

/**
 * The sheet that leaves kiosk mode: an admin confirms with a code sent to their
 * email. `onLeave` runs when the check accepts the code.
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
  const missing = check === adminCodeCheckMissing;
  const problemOr = (line: string) =>
    missing ? "The code cannot be checked yet." : line;

  return (
    <AdminCodeSheet
      open={open}
      title="Leave kiosk mode"
      confirmLabel="Leave"
      codeSentLine={(email) => `A code was sent to ${email}. Enter it here.`}
      requestCode={async (email) =>
        (await check.requestCode(email))
          ? undefined
          : problemOr("The code could not be sent.")
      }
      checkCode={async (email, code) =>
        (await check.checkCode(email, code))
          ? { accept: onLeave }
          : { problem: problemOr("That is not an admin's code.") }
      }
      onClose={onClose}
    />
  );
}

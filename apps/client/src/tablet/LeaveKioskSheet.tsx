import type { Bridge } from "@heem/bridge";
import { deviceWords } from "@heem/screens";
import { useRef } from "react";
import { deviceForm } from "../setup/device-form";
import { AdminCodeSheet } from "./AdminCodeSheet";
import { couldNotLeaveWords } from "./adminWords";
import { leaveKiosk } from "./kiosk";
import { useAdminCodeCheck } from "./useAdminCodeCheck";

/**
 * The sheet that leaves kiosk mode: an admin confirms with a code sent to every
 * admin's email. An accepted code leaves at once; Rust decides whether it may.
 */
export function LeaveKioskSheet({
  open,
  bridge,
  signedIn,
  onClose,
}: {
  open: boolean;
  bridge: Bridge;
  signedIn: boolean;
  onClose: () => void;
}) {
  const check = useAdminCodeCheck(bridge, signedIn);
  // Goes up at each close: a yes that comes after it leaves nothing.
  const visit = useRef(0);

  return (
    <AdminCodeSheet
      open={open}
      title="Leave kiosk mode"
      confirmLabel="Leave"
      requestCode={check.requestCode}
      checkCode={async (code) => {
        const asked = visit.current;
        const answer = await check.checkCode(code);
        if ("problem" in answer) return answer;
        // Closed meanwhile: the sheet drops this outcome.
        if (asked === visit.current) {
          try {
            await leaveKiosk();
          } catch {
            const problem = couldNotLeaveWords(deviceWords[deviceForm()]);
            return { problem, codeUsed: true };
          }
        }
        return { accept: () => {} };
      }}
      onClose={() => {
        visit.current += 1;
        onClose();
      }}
    />
  );
}

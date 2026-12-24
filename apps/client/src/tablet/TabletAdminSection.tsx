import { LockSimple } from "@heem/assets/icons";
import {
  DangerSettings,
  failureWords,
  type ResetDependencies,
  signOutSummaryOnTablet,
} from "@heem/screens";
import { Icon, List, Row, RowChevron, Surface } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import { AdminCodeSheet } from "./AdminCodeSheet";
import { bridgeAdminCodeCheck } from "./adminCodeCheck";
import { adminWords } from "./adminWords";

/** How long without a session before home counts as out of reach. */
const OUT_OF_REACH_AFTER_MS = 3_000;

/**
 * The end of the tablet's settings. Within reach of home it is the row "For an
 * admin", and after an admin's code the dangerous actions, until that
 * confirmation ends. Out of reach, anyone may reset the tablet; "Sign out" shows
 * greyed. When the server wants an admin to confirm again, the sheet opens.
 */
export function TabletAdminSection({
  reset,
  onSheetOpenChange,
}: {
  reset: ResetDependencies;
  /** Told when the sheet opens and closes, also when the settings close. */
  onSheetOpenChange?: (open: boolean) => void;
}) {
  const { bridge, signedIn } = reset;
  const check = useMemo(() => bridgeAdminCodeCheck(bridge), [bridge]);
  const [asking, setAsking] = useState(false);
  // The sheet opened by itself, because the server wants a confirmation again.
  const [askingAgain, setAskingAgain] = useState(false);
  useEffect(() => {
    if (!asking) return;
    onSheetOpenChange?.(true);
    return () => onSheetOpenChange?.(false);
  }, [asking, onSheetOpenChange]);
  const [confirmation, setConfirmation] = useState<{ seconds: number }>();
  const [working, setWorking] = useState(false);

  const [waitedOut, setWaitedOut] = useState(false);
  useEffect(() => {
    if (signedIn) return;
    const timer = window.setTimeout(
      () => setWaitedOut(true),
      OUT_OF_REACH_AFTER_MS,
    );
    return () => {
      window.clearTimeout(timer);
      setWaitedOut(false);
    };
  }, [signedIn]);
  const outOfReach = !signedIn && waitedOut;

  // The confirmation belongs to the connection, and ends by itself.
  useEffect(() => {
    if (!signedIn) setConfirmation(undefined);
  }, [signedIn]);
  useEffect(() => {
    if (!confirmation) return;
    const timer = window.setTimeout(
      () => setConfirmation(undefined),
      confirmation.seconds * 1000,
    );
    return () => window.clearTimeout(timer);
  }, [confirmation]);

  return (
    <>
      <div className="flex-none">
        {confirmation || outOfReach || working ? (
          <DangerSettings
            {...reset}
            adminConfirms
            signOutSummary={signOutSummaryOnTablet}
            signOutNeedsHome={outOfReach}
            onWorkingChange={setWorking}
            onConfirmationNeeded={() => {
              setConfirmation(undefined);
              setAskingAgain(true);
              setAsking(true);
            }}
          />
        ) : (
          <Surface className="overflow-hidden">
            <List>
              <Row
                leading={<Icon icon={LockSimple} />}
                title={adminWords.row}
                end={<RowChevron />}
                onClick={() => setAsking(true)}
              />
            </List>
          </Surface>
        )}
      </div>
      {/* Over the whole screen, not only the column of the settings. */}
      <AdminCodeSheet
        className="fixed!"
        open={asking}
        title={adminWords.sheetTitle}
        note={askingAgain ? failureWords.confirmation_needed : undefined}
        confirmLabel={adminWords.confirm}
        codeSentLine={() => adminWords.codeSent}
        requestCode={async (email) => {
          const answer = await check.requestCode(email);
          return answer === "asked" ? undefined : adminWords[answer];
        }}
        checkCode={async (email, code) => {
          const answer = await check.checkCode(email, code);
          if (answer.result !== "accepted")
            return { problem: adminWords[answer.result] };
          const seconds = answer.validForSeconds;
          return { accept: () => setConfirmation({ seconds }) };
        }}
        onClose={() => {
          setAsking(false);
          setAskingAgain(false);
        }}
      />
    </>
  );
}

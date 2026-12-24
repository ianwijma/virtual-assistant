import { LockSimple } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  DangerSettings,
  type DangerSettingsProps,
  failureWords,
  signOutSummaryOnTablet,
} from "@heem/screens";
import { Icon, List, Row, RowChevron, Surface } from "@heem/ui";
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { AdminCodeSheet } from "./AdminCodeSheet";
import { bridgeAdminCodeCheck } from "./adminCodeCheck";
import { adminWords } from "./adminWords";

/** How long without a session before home counts as out of reach. */
const OUT_OF_REACH_AFTER_MS = 3_000;

/** What the tablet's "Reset this app" and "Sign out" need. */
export type TabletReset = Pick<
  DangerSettingsProps,
  "runner" | "deviceId" | "signedIn"
>;

/**
 * The end of the tablet's settings. Within reach of home it is the row "For an
 * admin", and after an admin's code the dangerous actions, until that
 * confirmation ends. Out of reach, anyone may reset the tablet; "Sign out" shows
 * greyed. When the server wants an admin to confirm again, the sheet opens.
 */
export function TabletAdminSection({
  bridge,
  reset,
  onSheetOpenChange,
}: {
  bridge: Bridge;
  reset: TabletReset;
  /** Told when the sheet opens and closes, also when the settings close. */
  onSheetOpenChange?: (open: boolean) => void;
}) {
  const { runner, signedIn } = reset;
  const { working, failed } = useSyncExternalStore(
    runner.subscribe,
    runner.getSnapshot,
  );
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

  // The confirmation belongs to one connection. The number goes up each time
  // that one ends or another signs in, also when `signedIn` never went false.
  const connection = useRef(0);
  useEffect(() => {
    // A message kept from before is handed over inside `on`: not a change.
    let armed = false;
    const changed = () => {
      if (!armed) return;
      connection.current += 1;
      setConfirmation(undefined);
    };
    const stops = [
      bridge.on("session.connect_failed", changed),
      bridge.on("session.welcome", changed),
    ];
    armed = true;
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  // The server wants an admin to confirm again. The runner keeps the failure, so
  // one that came while the settings were closed is seen at the next opening.
  const confirmAgain = failed?.failure === "confirmation_needed";
  useEffect(() => {
    if (!confirmAgain) return;
    setConfirmation(undefined);
    setAskingAgain(true);
    setAsking(true);
    runner.dismiss();
  }, [confirmAgain, runner]);

  // It ends by itself.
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
        {/* While the runner works it stays, whatever the connection does. */}
        {confirmation || outOfReach || working ? (
          <DangerSettings
            {...reset}
            adminConfirms
            signOutSummary={signOutSummaryOnTablet}
            signOutNeedsHome={outOfReach}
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
        // Sent only while signed in: the core would keep a message while it
        // connects, and send it after the sheet was closed.
        requestCode={async (email) => {
          if (!signedIn) return adminWords.unreachable;
          const answer = await check.requestCode(email);
          return answer === "asked" ? undefined : adminWords[answer];
        }}
        checkCode={async (email, code) => {
          if (!signedIn) return { problem: adminWords.unreachable };
          const asked = connection.current;
          const answer = await check.checkCode(email, code);
          // An answer from before a change of connection holds for nothing.
          if (asked !== connection.current)
            return { problem: adminWords.unreachable };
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

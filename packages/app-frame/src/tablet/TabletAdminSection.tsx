import { LockSimple } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  DangerSettings,
  type DangerSettingsProps,
  failureWords,
  signOutSummaryOnHousehold,
} from "@heem/screens";
import { Icon, List, Row, RowChevron, Surface } from "@heem/ui";
import { useEffect, useState, useSyncExternalStore } from "react";
import { deviceForm } from "../setup/device-form";
import { AdminCodeSheet } from "./AdminCodeSheet";
import { adminWords } from "./adminWords";
import { type TabletAccent, TabletAccentRow } from "./TabletAccentPage";
import { useAdminCodeCheck } from "./useAdminCodeCheck";

/**
 * How long without a session before the page shows home as out of reach. A
 * reset asks anew in the app's side.
 */
const OUT_OF_REACH_AFTER_MS = 10_000;

/** What the tablet's "Reset this app" and "Sign out" need. */
export type TabletReset = Pick<
  DangerSettingsProps,
  "runner" | "deviceId" | "signedIn"
>;

/** An admin's confirmation: a new object for each code, so its time restarts. */
export type AdminConfirmation = { seconds: number };

/**
 * The end of the tablet's settings. The row "Accent" is always first: with a
 * confirmation it opens its page, without one it asks for an admin's code and
 * then opens it. Below it, within reach of home, is the row "For an admin", and
 * after an admin's code the dangerous actions, until that confirmation ends.
 * Out of reach, after 10 seconds without a session, anyone may reset the
 * tablet; "Sign out" shows greyed. When the server wants an admin to confirm
 * again, the sheet opens.
 */
export function TabletAdminSection({
  bridge,
  reset,
  onSheetOpenChange,
  accent,
  accentPageOpen,
  onOpenAccent,
  confirmation,
  onConfirmationChange,
}: {
  bridge: Bridge;
  reset: TabletReset;
  /** Held by the settings: a code on the accent's page renews it too. */
  confirmation: AdminConfirmation | undefined;
  onConfirmationChange: (next: AdminConfirmation | undefined) => void;
  accent: TabletAccent;
  accentPageOpen: boolean;
  onOpenAccent: () => void;
  /** Told when the sheet opens and closes, also when the settings close. */
  onSheetOpenChange?: (open: boolean) => void;
}) {
  const { runner, signedIn } = reset;
  const { working, failed } = useSyncExternalStore(
    runner.subscribe,
    runner.getSnapshot,
  );
  const [asking, setAsking] = useState(false);
  // The sheet opened by itself, because the server wants a confirmation again.
  const [askingAgain, setAskingAgain] = useState(false);
  // The row "Accent" asked: an accepted code opens its page too.
  const [askingForAccent, setAskingForAccent] = useState(false);
  useEffect(() => {
    if (!asking) return;
    onSheetOpenChange?.(true);
    return () => onSheetOpenChange?.(false);
  }, [asking, onSheetOpenChange]);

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

  // The confirmation belongs to one connection.
  const check = useAdminCodeCheck(bridge, signedIn, () =>
    onConfirmationChange(undefined),
  );

  // The server wants an admin to confirm again. The runner keeps the failure, so
  // one that came while the settings were closed, or hidden behind the accent's
  // page, is seen when they show again.
  const confirmAgain = failed?.failure === "confirmation_needed";
  useEffect(() => {
    // The sheet would open unseen behind the accent's page.
    if (!confirmAgain || accentPageOpen) return;
    onConfirmationChange(undefined);
    setAskingAgain(true);
    setAskingForAccent(false);
    setAsking(true);
    runner.dismiss();
  }, [confirmAgain, accentPageOpen, runner, onConfirmationChange]);

  // It ends by itself.
  useEffect(() => {
    if (!confirmation) return;
    const timer = window.setTimeout(
      () => onConfirmationChange(undefined),
      confirmation.seconds * 1000,
    );
    return () => window.clearTimeout(timer);
  }, [confirmation, onConfirmationChange]);

  return (
    <>
      <div className="flex flex-none flex-col gap-6">
        <TabletAccentRow
          accent={accent}
          active={!accentPageOpen}
          onOpen={() => {
            if (confirmation) {
              onOpenAccent();
              return;
            }
            setAskingForAccent(true);
            setAsking(true);
          }}
        />
        {/* While the runner works it stays, whatever the connection does. */}
        {confirmation || outOfReach || working ? (
          <DangerSettings
            {...reset}
            adminConfirms
            form={deviceForm()}
            signOutSummary={signOutSummaryOnHousehold(deviceForm())}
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
        requestCode={check.requestCode}
        checkCode={async (code) => {
          const answer = await check.checkCode(code);
          if ("problem" in answer) return answer;
          const seconds = answer.validForSeconds;
          // Read here: the sheet closes, which forgets it, before `accept`.
          const thenAccent = askingForAccent;
          return {
            accept: () => {
              onConfirmationChange({ seconds });
              if (thenAccent) onOpenAccent();
            },
          };
        }}
        onClose={() => {
          setAsking(false);
          setAskingAgain(false);
          setAskingForAccent(false);
        }}
      />
    </>
  );
}

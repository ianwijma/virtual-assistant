import { LockSimple } from "@heem/assets/icons";
import type { Bridge, DeviceForm } from "@heem/bridge";
import {
  DangerSettings,
  type DangerSettingsProps,
  failureWords,
  signOutSummaryOnHousehold,
} from "@heem/screens";
import { Icon, List, Row, RowChevron, Surface } from "@heem/ui";
import {
  type ReactNode,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { AdminCodeSheet } from "./AdminCodeSheet";
import { adminWords } from "./adminWords";
import { useAdminCodeCheck } from "./useAdminCodeCheck";

/**
 * How long without a session before the page shows home as out of reach. A
 * reset asks anew in the app's side.
 */
const OUT_OF_REACH_AFTER_MS = 10_000;

/** What "Reset this app" and "Sign out" of a household device need. */
export type HouseholdReset = Pick<
  DangerSettingsProps,
  "runner" | "deviceId" | "signedIn"
> & {
  /**
   * This page and its server are of versions that do not work together. Home is in
   * reach then, so only an admin may reset, and on the page that fits: this one
   * offers no dangerous action.
   */
  isOtherVersion?: boolean;
};

/** An admin's confirmation: a new object for each code, so its time restarts. */
export type AdminConfirmation = { seconds: number };

/**
 * The dangerous actions of a household device. Within reach of home there is the
 * row "For an admin", and after an admin's code the actions, until that
 * confirmation ends. Out of reach, after 10 seconds without a session, anyone
 * may reset the device; "Sign out" shows greyed. When the server wants an admin
 * to confirm again, the sheet opens.
 */
export function AdminDangerSection({
  bridge,
  reset: { isOtherVersion, ...reset },
  form,
  onSheetOpenChange,
  confirmation,
  onConfirmationChange,
  isCovered = false,
  rowsBefore,
}: {
  bridge: Bridge;
  reset: HouseholdReset;
  /** What the texts call the device. */
  form: DeviceForm;
  /** Held by the settings: a code on another page renews it too. */
  confirmation: AdminConfirmation | undefined;
  onConfirmationChange: (next: AdminConfirmation | undefined) => void;
  /** Told when the sheet opens and closes, also when the settings close. */
  onSheetOpenChange?: (open: boolean) => void;
  /** Another page covers this one: the sheet waits, since nobody would see it. */
  isCovered?: boolean;
  /**
   * What stands above it. `afterConfirmation` runs its argument at once with a
   * confirmation, and else after an admin's code.
   */
  rowsBefore?: (afterConfirmation: (go: () => void) => void) => ReactNode;
}) {
  const { runner, signedIn } = reset;
  const { working, failed } = useSyncExternalStore(
    runner.subscribe,
    runner.getSnapshot,
  );
  const [asking, setAsking] = useState(false);
  // The sheet opened by itself, because the server wants a confirmation again.
  const [askingAgain, setAskingAgain] = useState(false);
  // What a row above asked the code for.
  const goAfterCode = useRef<(() => void) | undefined>(undefined);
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
  // one that came while the settings were closed, or hidden behind another page,
  // is seen when they show again.
  const confirmAgain = failed?.failure === "confirmation_needed";
  useEffect(() => {
    if (!confirmAgain || isCovered) return;
    onConfirmationChange(undefined);
    setAskingAgain(true);
    goAfterCode.current = undefined;
    setAsking(true);
    runner.dismiss();
  }, [confirmAgain, isCovered, runner, onConfirmationChange]);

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
        {rowsBefore?.((go) => {
          if (confirmation) {
            go();
            return;
          }
          goAfterCode.current = go;
          setAsking(true);
        })}
        {/* While the runner works it stays, whatever the connection does. */}
        {isOtherVersion && !working ? null : confirmation ||
          outOfReach ||
          working ? (
          <DangerSettings
            {...reset}
            adminConfirms
            form={form}
            signOutSummary={signOutSummaryOnHousehold(form)}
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
          const go = goAfterCode.current;
          return {
            accept: () => {
              onConfirmationChange({ seconds });
              go?.();
            },
          };
        }}
        onClose={() => {
          setAsking(false);
          setAskingAgain(false);
          goAfterCode.current = undefined;
        }}
      />
    </>
  );
}

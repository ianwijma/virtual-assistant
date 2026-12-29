import {
  type AdminConfirmation,
  AdminDangerSection,
} from "@heem/app-frame/admin-danger-section";
import type { Bridge } from "@heem/bridge";
import {
  DangerSettings,
  type ResetRunner,
  signOutSummaryOnHousehold,
} from "@heem/screens";
import { BackLink, OutOfReachBanner, PageHead } from "@heem/ui";
import { useState, useSyncExternalStore } from "react";

/**
 * The settings of a household browser until its own take their place: only
 * "Reset this app" and "Sign out", by the rules of the household tablet. Also
 * what a personal browser shows while it is cleared, by the rules of the phone.
 */
export function SettingsPage(props: {
  bridge: Bridge;
  runner: ResetRunner;
  isHousehold: boolean;
  /** This device's id while home has it signed in. */
  signedInDevice?: string;
  /** The core is closed to clear the browser: there is no way back. */
  isClearing: boolean;
  /** Set while this page does not fit the server: loads the one that does. */
  onUpdate?: () => void;
  onBack: () => void;
}) {
  const { bridge, runner, isHousehold, signedInDevice, isClearing } = props;
  const { working, restartDue } = useSyncExternalStore(
    runner.subscribe,
    runner.getSnapshot,
  );
  const [confirmation, setConfirmation] = useState<AdminConfirmation>();
  const reset = {
    runner,
    deviceId: signedInDevice,
    signedIn: signedInDevice !== undefined,
  };
  return (
    <main className="mx-auto flex min-h-[100dvh] w-full max-w-[600px] flex-col gap-4 p-6">
      {isClearing ? null : (
        <div>
          <BackLink onClick={props.onBack}>Back</BackLink>
        </div>
      )}
      <PageHead title="Settings" />
      {isHousehold && props.onUpdate && !working && !restartDue ? (
        // Home is in reach, so only an admin may reset: on the page that fits.
        <OutOfReachBanner onTryAgain={props.onUpdate} />
      ) : isHousehold && !restartDue ? (
        <AdminDangerSection
          bridge={bridge}
          reset={reset}
          form="web_app"
          confirmation={confirmation}
          onConfirmationChange={setConfirmation}
        />
      ) : (
        // After a clearing that failed only that is left: it needs no admin.
        <DangerSettings
          {...reset}
          form="web_app"
          signOutSummary={
            isHousehold ? signOutSummaryOnHousehold("web_app") : undefined
          }
        />
      )}
    </main>
  );
}

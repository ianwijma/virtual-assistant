import {
  DangerSettings,
  type ResetRunner,
  signOutSummaryOnHousehold,
} from "@heem/screens";
import { PageHead } from "@heem/ui";

/**
 * What stays of the settings while the browser is cleared, and after that
 * failed. The core is closed, so there is no way back, and nothing asks home or
 * an admin any more: the reset or the sign-out has begun.
 */
export function SettingsPage(props: {
  runner: ResetRunner;
  isHousehold: boolean;
}) {
  return (
    <main className="mx-auto flex min-h-[100dvh] w-full max-w-[600px] flex-col gap-4 p-6">
      <PageHead title="Settings" />
      <DangerSettings
        runner={props.runner}
        signedIn={false}
        form="web_app"
        signOutSummary={
          props.isHousehold ? signOutSummaryOnHousehold("web_app") : undefined
        }
      />
    </main>
  );
}

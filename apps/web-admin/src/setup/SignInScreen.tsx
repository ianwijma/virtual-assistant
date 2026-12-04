import type { Bridge } from "@heem/bridge";
import { useMemo } from "react";
import {
  keepNotice,
  listPeopleOnServer,
  NOT_AN_ADMIN,
  type Opened,
  signOut,
  takeNotice,
} from "./firstRun";
import { SignInPane } from "./SetupScreen";

/**
 * The sign-in of a household that is set up: the email and code steps of the
 * set-up without its dots, then People. Only an admin may sign in: a browser
 * of anyone else is removed again and the form says why after a reload.
 */
export function SignInScreen(props: {
  bridge: Bridge;
  householdName: string;
  onDone: (opened: Opened) => void;
}) {
  const { bridge, householdName, onDone } = props;
  const notice = useMemo(() => takeNotice(), []);

  return (
    <SignInPane
      bridge={bridge}
      plain
      notice={notice}
      onContinue={async (_email, device) => {
        try {
          await listPeopleOnServer(bridge);
        } catch {
          // Not an admin: take this browser out again, then start over.
          await signOut(bridge, device);
          keepNotice(NOT_AN_ADMIN);
          window.location.reload();
          // The page is going away; the button stays busy until then.
          await new Promise<never>(() => {});
        }
        onDone({ householdName, device });
      }}
    />
  );
}

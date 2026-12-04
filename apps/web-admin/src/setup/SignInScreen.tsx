import type { Bridge } from "@heem/bridge";
import { useMemo } from "react";
import { takeNotice } from "./firstRun";
import { SignInPane } from "./SetupScreen";

/**
 * The sign-in of a household that is set up: the email and code steps of the
 * set-up without its dots. Where it goes next is decided by `onSignedIn`, which
 * routes like the start-up does. Only an admin may sign in: a browser of anyone
 * else is removed again and the form says why after a reload.
 */
export function SignInScreen(props: {
  bridge: Bridge;
  householdName: string;
  /** May throw: the line is shown under the field. */
  onSignedIn: (device: string) => Promise<void>;
}) {
  const { bridge, onSignedIn } = props;
  const notice = useMemo(() => takeNotice(), []);

  return (
    <SignInPane
      bridge={bridge}
      plain
      notice={notice}
      onContinue={(_email, device) => onSignedIn(device)}
    />
  );
}

import type { Bridge } from "@heem/bridge";
import { useEffect, useRef, useState } from "react";
import { openedLink } from "../openedLink";
import { redeemAdminLink, registerBrowser, takeNotice } from "./firstRun";
import { SignInPane } from "./SetupScreen";

/**
 * The sign-in of a household that is set up: the email and code steps of the
 * set-up without its dots. Where it goes next is decided by `onSignedIn`, which
 * routes like the start-up does. Only an admin may sign in: a browser of anyone
 * else is removed again and the form says why after a reload.
 *
 * A page opened with a link of the desktop or the phone redeems that link
 * once, instead of asking for a code.
 */
export function SignInScreen(props: {
  bridge: Bridge;
  householdName: string;
  /** May throw: the line is shown under the field. */
  onSignedIn: (device: string) => Promise<void>;
}) {
  const { bridge, onSignedIn } = props;
  const [notice, setNotice] = useState(() => takeNotice());
  const started = useRef(false);
  const signedIn = useRef(onSignedIn);
  signedIn.current = onSignedIn;

  useEffect(() => {
    if (started.current) return;
    const token = openedLink.adminLink;
    if (!token) return;
    started.current = true;
    openedLink.adminLink = undefined;
    void (async () => {
      try {
        await redeemAdminLink(bridge, token);
        const device = await registerBrowser(bridge, navigator.userAgent);
        await signedIn.current(device);
      } catch (error) {
        setNotice(error instanceof Error ? error.message : String(error));
      }
    })();
  }, [bridge]);

  return (
    <SignInPane
      bridge={bridge}
      plain
      notice={notice}
      onContinue={(_email, device) => onSignedIn(device)}
    />
  );
}

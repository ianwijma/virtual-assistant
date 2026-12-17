import type { Bridge } from "@heem/bridge";
import { useEffect, useRef, useState } from "react";
import {
  adminLinkToken,
  redeemAdminLink,
  registerBrowser,
  takeNotice,
} from "./firstRun";
import { SignInPane } from "./SetupScreen";

/**
 * The sign-in of a household that is set up: the email and code steps of the
 * set-up without its dots. Where it goes next is decided by `onSignedIn`, which
 * routes like the start-up does. Only an admin may sign in: a browser of anyone
 * else is removed again and the form says why after a reload.
 *
 * A page opened with `?admin_link=` (from the phone) redeems that link once,
 * instead of asking for a code.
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
    const token = adminLinkToken(window.location.search);
    if (!token) return;
    started.current = true;
    // Gone from the address at once, so a reload does not use it again.
    const url = new URL(window.location.href);
    url.searchParams.delete("admin_link");
    history.replaceState(history.state, "", url);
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

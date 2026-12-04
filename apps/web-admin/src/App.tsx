import type { Bridge, SetupNeeded, Welcome } from "@heem/bridge";
import { useEffect, useMemo, useState } from "react";
import { Frame } from "./frame/Frame";
import { createFakeAssistantInterface } from "./setup/assistants";
import { type Opened, setupStepOf } from "./setup/firstRun";
import { SetupScreen } from "./setup/SetupScreen";
import { SignInScreen } from "./setup/SignInScreen";

/** Where the panel starts: what the server and the core said decide. */
export type Start =
  | {
      page: "setup";
      mailAccountSet: boolean;
      resume?: { step: number; householdName: string; device?: string };
    }
  | { page: "signin"; householdName: string }
  | { page: "frame"; opened: Opened };

// The set-up steps of the browser that is signed in: the household step comes first.
const HOUSEHOLD_STEP = 3;

/**
 * The page the core kept before a reload, with the welcome and the set-up the
 * server offered after it (`needed` is absent when none was offered).
 *
 * - Set-up offered, not signed in: the first set-up, at the mail or email step
 *   the location names, else the welcome.
 * - Set-up offered, signed in: on at the household step or a later one.
 * - No set-up offered, signed in: the panel; a stored set-up step is stale.
 * - No set-up offered, not signed in: the sign-in form.
 */
export function startFrom(
  location: string | undefined,
  welcome: Welcome,
  needed?: SetupNeeded,
): Start {
  const householdName = welcome.household_name;
  const device = welcome.device;
  const step = location === undefined ? undefined : setupStepOf(location);
  if (needed === undefined) {
    if (device === undefined) return { page: "signin", householdName };
    const person = location?.startsWith("people/")
      ? location.slice("people/".length)
      : undefined;
    return {
      page: "frame",
      opened: { householdName, device, personId: person },
    };
  }
  const mailAccountSet = needed.mail_account_set;
  if (device !== undefined) {
    return {
      page: "setup",
      mailAccountSet,
      resume: {
        step: Math.max(HOUSEHOLD_STEP, step ?? HOUSEHOLD_STEP),
        householdName,
        device,
      },
    };
  }
  // Before the sign-in only the mail and email steps can be reloaded.
  if (step === 1 || step === 2) {
    return {
      page: "setup",
      mailAccountSet,
      resume: { step: mailAccountSet ? 2 : 1, householdName },
    };
  }
  return { page: "setup", mailAccountSet };
}

/** The first-run set-up or the sign-in, then the admin panel on the People page. */
export function App(props: { bridge: Bridge }) {
  const { bridge } = props;
  const [start, setStart] = useState<Start>();
  const [opened, setOpened] = useState<Opened>();
  const assistants = useMemo(() => createFakeAssistantInterface(), []);

  // The kept location comes before the welcome, and `setup.needed` right after
  // it. A ping goes after both, and its answer comes after both: then it is
  // known whether the server offered the set-up.
  useEffect(() => {
    let location: string | undefined;
    let needed: SetupNeeded | undefined;
    let decided = false;
    const stopLocation = bridge.on("session.page_location", (body) => {
      if (!decided) location = body.location;
      // A location kept after this point is the page's own: not for the start.
    });
    // Not stopped by `decided`: it comes after the welcome, before the pong.
    const stopNeeded = bridge.on("setup.needed", (body) => {
      needed = body;
    });
    const stopWelcome = bridge.on("session.welcome", (body) => {
      if (decided) return;
      decided = true;
      bridge
        .request("health.ping", {})
        .then(() => setStart(startFrom(location, body, needed)))
        .catch(() => {});
    });
    return () => {
      stopLocation();
      stopNeeded();
      stopWelcome();
    };
  }, [bridge]);

  const shown = opened ?? (start?.page === "frame" ? start.opened : undefined);
  if (shown) return <Frame bridge={bridge} opened={shown} />;
  if (!start || start.page === "frame") return null;
  if (start.page === "signin") {
    return (
      <SignInScreen
        bridge={bridge}
        householdName={start.householdName}
        onDone={setOpened}
      />
    );
  }
  return (
    <SetupScreen
      bridge={bridge}
      assistants={assistants}
      mailAccountSet={start.mailAccountSet}
      resume={start.resume}
      onDone={setOpened}
    />
  );
}

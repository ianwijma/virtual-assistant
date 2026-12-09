import type { Bridge, SetupNeeded, Welcome } from "@heem/bridge";
import { Banner } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import { Frame } from "./frame/Frame";
import { createFakeAssistantInterface } from "./setup/assistants";
import {
  checkAdmin,
  NOT_AN_ADMIN,
  type Opened,
  refuseSignIn,
  trackAssignedAssistants,
} from "./setup/firstRun";
import { SetupScreen } from "./setup/SetupScreen";
import { SignInScreen } from "./setup/SignInScreen";
import { type Route, startRoute } from "./startRoute";

/** Where the panel starts: the route, with what the screens need besides it. */
export type Start = {
  route: Route;
  householdName: string;
  device?: string;
  mailAccountSet: boolean;
};

/**
 * Decides the first screen from what the server and the core said. The same
 * path runs at start-up, after a reload and after a sign-in (`afterSignIn`,
 * on the connection that has just been granted).
 *
 * A signed-in browser is asked `people.list` first: only an admin stays. The
 * default assistant exists when the server offered no set-up; after a sign-in
 * the server does not offer it again, so the assigned assistants tell.
 */
export async function chooseStart(
  bridge: Bridge,
  welcome: Pick<Welcome, "household_name" | "device">,
  location: string | undefined,
  needed: SetupNeeded | undefined,
  assignedAssistants: () => number,
  afterSignIn = false,
): Promise<Start> {
  const device = welcome.device;
  const signedIn = device !== undefined;
  const admin = signedIn ? await checkAdmin(bridge) : "unchecked";
  let defaultAssistantExists = false;
  if (signedIn && admin === "admin") {
    if (afterSignIn) {
      // A ping after the sign-in makes sure `assistants.assigned` has come;
      // the listener was attached when the panel started.
      await bridge.request("health.ping", {});
      defaultAssistantExists = assignedAssistants() > 0;
    } else {
      defaultAssistantExists = needed === undefined;
    }
  }
  const route = startRoute({
    location,
    signedIn,
    admin,
    setupNeeded: needed !== undefined || (signedIn && !defaultAssistantExists),
    mailAccountSet: needed?.mail_account_set ?? false,
    defaultAssistantExists,
  });
  return {
    route,
    householdName: welcome.household_name,
    device,
    mailAccountSet: needed?.mail_account_set ?? false,
  };
}

/** The first-run set-up or the sign-in, then the admin panel on the People page. */
export function App(props: { bridge: Bridge }) {
  const { bridge } = props;
  const [start, setStart] = useState<Start>();
  const [opened, setOpened] = useState<Opened>();
  // The kept place of the start-up, for a sign-in that comes later.
  const [location, setLocation] = useState<string>();
  const assistants = useMemo(() => createFakeAssistantInterface(), []);
  // Listens from the start, for as long as the connection lives, so
  // `assistants.assigned` is never missed.
  const assigned = useMemo(() => trackAssignedAssistants(bridge), [bridge]);

  // The kept location comes before the welcome, and `setup.needed` right after
  // it. A ping goes after both, and its answer comes after both: then it is
  // known whether the server offered the set-up.
  useEffect(() => {
    let kept: string | undefined;
    let needed: SetupNeeded | undefined;
    let decided = false;
    const stopLocation = bridge.on("session.page_location", (body) => {
      if (!decided) kept = body.location;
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
        .then(() => chooseStart(bridge, body, kept, needed, assigned.count))
        .then((chosen) => {
          setLocation(kept);
          setStart(chosen);
        })
        .catch(() => {});
    });
    return () => {
      stopLocation();
      stopNeeded();
      stopWelcome();
    };
  }, [bridge, assigned]);

  if (opened) return <Frame bridge={bridge} opened={opened} />;
  if (!start) return null;
  const { route, householdName, device, mailAccountSet } = start;
  switch (route.screen) {
    case "check":
      return null;
    case "offline":
      return (
        <div className="p-6">
          <Banner kind="error">
            Cannot reach the server. Reload to try again.
          </Banner>
        </div>
      );
    case "refused":
      return <Refusing bridge={bridge} device={device} />;
    case "people":
    case "person":
    case "feature":
      return (
        <Frame
          bridge={bridge}
          opened={{
            householdName,
            device,
            personId: route.screen === "person" ? route.id : undefined,
            featureName: route.screen === "feature" ? route.name : undefined,
          }}
        />
      );
    case "signin":
      return (
        <SignInScreen
          bridge={bridge}
          householdName={householdName}
          onSignedIn={async (signedDevice) => {
            const chosen = await chooseStart(
              bridge,
              { household_name: householdName, device: signedDevice },
              location,
              undefined,
              assigned.count,
              true,
            );
            if (chosen.route.screen === "refused") {
              return refuseSignIn(bridge, signedDevice);
            }
            setStart(chosen);
          }}
        />
      );
    case "welcome":
    case "setup":
      return (
        <SetupScreen
          bridge={bridge}
          assistants={assistants}
          mailAccountSet={mailAccountSet}
          resume={
            route.screen === "setup"
              ? { step: route.step, householdName, device }
              : undefined
          }
          onDone={setOpened}
        />
      );
  }
}

/** A restored sign-in that is not an admin's: the same clean-up as a refused sign-in. */
function Refusing(props: { bridge: Bridge; device?: string }) {
  const { bridge, device } = props;
  const [problem, setProblem] = useState("");
  useEffect(() => {
    if (device === undefined) return;
    refuseSignIn(bridge, device).catch((error: Error) =>
      setProblem(error.message),
    );
  }, [bridge, device]);
  return (
    <div className="p-6">
      <Banner kind="error">{problem || NOT_AN_ADMIN}</Banner>
    </div>
  );
}

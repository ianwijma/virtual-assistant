import type { Bridge, Role, SetupNeeded, Welcome } from "@heem/bridge";
import { useEffect, useMemo, useState } from "react";
import { Frame } from "./frame/Frame";
import { createAssistantInterface } from "./setup/assistants";
import {
  type Opened,
  trackAssignedAssistants,
  trackGrant,
} from "./setup/firstRun";
import { SetupScreen } from "./setup/SetupScreen";
import { SignInScreen } from "./setup/SignInScreen";
import { type Route, startRoute } from "./startRoute";

/** Where the panel starts: the route, with what the screens need besides it. */
export type Start = {
  route: Route;
  householdName: string;
  device?: string;
  person?: string;
  role?: Role;
  mailAccountSet: boolean;
};

/**
 * Decides the first screen from what the server and the core said. The same
 * path runs at start-up, after a reload and after a sign-in (`afterSignIn`,
 * on the connection that has just been granted).
 *
 * The role comes from the welcome, or from the grant after a sign-in: a
 * member goes to their own page. The default assistant exists when the server
 * offered no set-up; after a sign-in the server does not offer it again, so
 * the assigned assistants tell.
 */
export async function chooseStart(
  bridge: Bridge,
  welcome: Pick<Welcome, "household_name" | "device" | "person" | "role">,
  location: string | undefined,
  needed: SetupNeeded | undefined,
  assignedAssistants: () => number,
  afterSignIn = false,
): Promise<Start> {
  const { device, person, role } = welcome;
  const signedIn = device !== undefined;
  let defaultAssistantExists = false;
  if (signedIn && role === "admin") {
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
    role,
    setupNeeded: needed !== undefined || (signedIn && !defaultAssistantExists),
    mailAccountSet: needed?.mail_account_set ?? false,
    defaultAssistantExists,
  });
  return {
    route,
    householdName: welcome.household_name,
    device,
    person,
    role,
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
  const assistants = useMemo(() => createAssistantInterface(), []);
  // Listens from the start, for as long as the connection lives, so
  // `assistants.assigned` is never missed.
  const assigned = useMemo(() => trackAssignedAssistants(bridge), [bridge]);
  // The same for `signin.granted`: it carries the role of a fresh sign-in.
  const grant = useMemo(() => trackGrant(bridge), [bridge]);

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
  const { route, householdName, device, person, role, mailAccountSet } = start;
  switch (route.screen) {
    case "member":
      return (
        <Frame
          bridge={bridge}
          opened={{ householdName, device, person, role: "member" }}
        />
      );
    case "people":
    case "person":
      return (
        <Frame
          bridge={bridge}
          opened={{
            householdName,
            device,
            person,
            role,
            personId: route.screen === "person" ? route.id : undefined,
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
              {
                household_name: householdName,
                device: signedDevice,
                ...grant.granted(),
              },
              location,
              undefined,
              assigned.count,
              true,
            );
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
          // The set-up is always made by the first admin.
          onDone={(done) => setOpened({ ...done, role: "admin" })}
        />
      );
  }
}

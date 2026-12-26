import { SignOut as SignOutIcon } from "@heem/assets/icons";
import type { Bridge, Role, SetupNeeded, Welcome } from "@heem/bridge";
import { AdminReach, onWelcome } from "@heem/screens";
import { Banner, Button, OutOfReachBanner } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import { Frame } from "./frame/Frame";
import { createAssistantInterface } from "./setup/assistants";
import {
  type Opened,
  signOut,
  trackAssignedAssistants,
  trackGrant,
} from "./setup/firstRun";
import { SetupScreen } from "./setup/SetupScreen";
import { SignInScreen } from "./setup/SignInScreen";
import { type Route, startLocation, startRoute } from "./startRoute";
import { forgetTyped } from "./typed/keptTyped";

/** How long the start-up waits for the welcome and the pong. */
const START_WAIT_MS = 15_000;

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
    person,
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
  const [panelOpen, setPanelOpen] = useState(false);
  return (
    <AdminReach bridge={bridge} panelOpen={panelOpen}>
      <Screens bridge={bridge} onStarted={setPanelOpen} />
    </AdminReach>
  );
}

function Screens(props: {
  bridge: Bridge;
  onStarted: (started: boolean) => void;
}) {
  const { bridge, onStarted } = props;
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
  const [offline, setOffline] = useState(false);

  // A sign-in through the set-up wizard continues the set-up only for an
  // admin: a tab that kept the wizard open after another browser finished the
  // set-up must not lead a member into it. Anyone else leaves the wizard.
  useEffect(
    () =>
      bridge.on("signin.granted", (body) => {
        if (body.role === "admin") return;
        setStart(
          (now) =>
            now && {
              ...now,
              device: body.device,
              person: body.person,
              role: body.role,
              route: startRoute({
                signedIn: true,
                role: body.role,
                person: body.person,
                setupNeeded: false,
                mailAccountSet: now.mailAccountSet,
                defaultAssistantExists: false,
              }),
            },
        );
      }),
    [bridge],
  );

  // The page an app's link asks for (`?page=`) is read once and not kept in
  // the address: a reload opens the page the person is on by then.
  const [asked] = useState(() => window.location.search);
  useEffect(() => {
    const url = new URL(window.location.href);
    if (!url.searchParams.has("page")) return;
    url.searchParams.delete("page");
    history.replaceState(history.state, "", url);
  }, []);

  // The kept location comes before the welcome, and `setup.needed` right after
  // it. A ping goes after both, and its answer comes after both: then it is
  // known whether the server offered the set-up.
  useEffect(() => {
    let kept: string | undefined;
    let needed: SetupNeeded | undefined;
    let decided = false;
    let started = false;
    // No welcome or no pong in time: say so, instead of a blank page.
    const timer = setTimeout(() => {
      if (!started) setOffline(true);
    }, START_WAIT_MS);
    const stopLocation = bridge.on("session.page_location", (body) => {
      if (!decided) kept = body.location;
      // A location kept after this point is the page's own: not for the start.
    });
    // Not stopped by `decided`: it comes after the welcome, before the pong.
    const stopNeeded = bridge.on("setup.needed", (body) => {
      needed = body;
    });
    // Shared with `AdminReach`, which listens after this.
    const stopWelcome = onWelcome(bridge, (body) => {
      if (decided) return;
      decided = true;
      bridge
        .request("health.ping", {})
        .then(() => {
          kept = startLocation(asked, kept);
          return chooseStart(bridge, body, kept, needed, assigned.count);
        })
        .then((chosen) => {
          started = true;
          setLocation(kept);
          setStart(chosen);
          onStarted(true);
        })
        // The connection was lost meanwhile: start again at the next welcome.
        // The timer says so when that takes too long.
        .catch(() => {
          decided = false;
        });
    });
    return () => {
      clearTimeout(timer);
      stopLocation();
      stopNeeded();
      stopWelcome();
    };
  }, [bridge, assigned, onStarted, asked]);

  // The phone's one-time link is not kept in the address where the browser is
  // already signed in (the sign-in screen takes it out itself, after use).
  const routeScreen = start?.route.screen;
  // What was typed for a screen this browser is not on any more is forgotten:
  // of a set-up that is done, and of the person who was signed in before.
  useEffect(() => {
    if (routeScreen === undefined) return;
    if (routeScreen !== "setup" && routeScreen !== "welcome") {
      forgetTyped("setup/");
    }
    if (!["people", "person", "feature", "member"].includes(routeScreen)) {
      forgetTyped("features/", "panel/");
    }
  }, [routeScreen]);
  useEffect(() => {
    if (routeScreen === undefined || routeScreen === "signin") return;
    const url = new URL(window.location.href);
    if (!url.searchParams.has("admin_link")) return;
    url.searchParams.delete("admin_link");
    history.replaceState(history.state, "", url);
  }, [routeScreen]);

  if (opened) return <Frame bridge={bridge} opened={opened} />;
  if (!start) {
    return offline ? (
      <div className="pt-[var(--safe-top)] pr-[var(--safe-right)] pl-[var(--safe-left)]">
        <OutOfReachBanner onTryAgain={() => window.location.reload()} />
      </div>
    ) : null;
  }
  const { route, householdName, device, person, role, mailAccountSet } = start;
  switch (route.screen) {
    case "no_person":
      return <NoPerson bridge={bridge} device={device} />;
    case "member":
      return (
        <Frame
          bridge={bridge}
          opened={{ householdName, device, person, role: "member" }}
        />
      );
    case "people":
    case "person":
    case "feature":
      return (
        <Frame
          bridge={bridge}
          opened={{
            householdName,
            device,
            person,
            role,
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
          onDone={(done) =>
            setOpened({
              person: person ?? grant.granted().person,
              ...done,
              role: "admin",
            })
          }
        />
      );
  }
}

/** A sign-in that is not a person's, such as a household device: sign out to sign in as one. */
function NoPerson(props: { bridge: Bridge; device?: string }) {
  const { bridge, device } = props;
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  return (
    <div className="flex flex-col items-start gap-3 pt-[max(var(--s-6),var(--safe-top))] pr-[max(var(--s-6),var(--safe-right))] pb-6 pl-[max(var(--s-6),var(--safe-left))]">
      <Banner kind="error">
        {problem ||
          "This browser is signed in as a household device, not as a person. Sign out, then sign in with your email."}
      </Banner>
      {device !== undefined ? (
        <Button
          kind="quiet"
          icon={<SignOutIcon />}
          disabled={busy}
          onClick={() => {
            setBusy(true);
            setProblem("");
            signOut(bridge, device).then(
              () => window.location.reload(),
              (error: Error) => {
                setBusy(false);
                setProblem(error.message);
              },
            );
          }}
        >
          Sign out
        </Button>
      ) : null}
    </div>
  );
}

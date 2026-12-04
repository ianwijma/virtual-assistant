import type { Bridge, Welcome } from "@heem/bridge";
import { useEffect, useMemo, useState } from "react";
import { Frame } from "./frame/Frame";
import { createFakeAssistantInterface } from "./setup/assistants";
import { type Opened, setupStepOf } from "./setup/firstRun";
import { SetupScreen } from "./setup/SetupScreen";

/** Where the panel starts: the first message of the core decides. */
type Start =
  | {
      page: "setup";
      resume?: { step: number; householdName: string; device: string };
    }
  | { page: "frame"; opened: Opened };

/**
 * The page the core kept before a reload, with the welcome that follows it.
 * Without a kept location, or without a signed-in device, the set-up starts
 * from the first step.
 */
export function startFrom(
  location: string | undefined,
  welcome: Welcome,
): Start {
  const device = welcome.device;
  if (location === undefined || device === undefined) return { page: "setup" };
  if (location === "people") {
    return {
      page: "frame",
      opened: { householdName: welcome.household_name, device },
    };
  }
  const step = setupStepOf(location);
  if (step === undefined) return { page: "setup" };
  return {
    page: "setup",
    resume: { step, householdName: welcome.household_name, device },
  };
}

/** The first-run set-up, then the admin panel on the People page. */
export function App(props: { bridge: Bridge }) {
  const { bridge } = props;
  const [start, setStart] = useState<Start>();
  const [opened, setOpened] = useState<Opened>();
  const assistants = useMemo(() => createFakeAssistantInterface(), []);

  // The kept location comes before the welcome, so it is already here when the
  // welcome arrives. Both are taken from the messages kept until now.
  useEffect(() => {
    let location: string | undefined;
    let decided = false;
    const stopLocation = bridge.on("session.page_location", (body) => {
      if (!decided) location = body.location;
    });
    const stopWelcome = bridge.on("session.welcome", (body) => {
      if (decided) return;
      decided = true;
      setStart(startFrom(location, body));
    });
    return () => {
      stopLocation();
      stopWelcome();
    };
  }, [bridge]);

  const shown = opened ?? (start?.page === "frame" ? start.opened : undefined);
  if (shown) return <Frame bridge={bridge} opened={shown} />;
  if (!start) return null;
  return (
    <SetupScreen
      bridge={bridge}
      assistants={assistants}
      resume={start.page === "setup" ? start.resume : undefined}
      onDone={setOpened}
    />
  );
}

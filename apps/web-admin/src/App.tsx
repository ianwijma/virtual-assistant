import type { Bridge } from "@heem/bridge";
import { useMemo, useState } from "react";
import { Frame } from "./frame/Frame";
import { createFakeAssistantInterface } from "./setup/assistants";
import type { Household } from "./setup/firstRun";
import { SetupScreen } from "./setup/SetupScreen";

/** The first-run set-up, then the admin panel on the People page. */
export function App(props: { bridge: Bridge }) {
  const [household, setHousehold] = useState<Household>();
  const assistants = useMemo(() => createFakeAssistantInterface(), []);
  if (household) return <Frame household={household} />;
  return (
    <SetupScreen
      bridge={props.bridge}
      assistants={assistants}
      onDone={setHousehold}
    />
  );
}

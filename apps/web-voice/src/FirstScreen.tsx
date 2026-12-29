import { logo } from "@heem/assets/logo";
import { Button, OutOfReachBanner } from "@heem/ui";
import type { SetUpAs } from "./session";

/** How far this page is with its server. */
export type Connection =
  | "connecting"
  | "connected"
  /** Lost, or not made. The core tries again by itself. */
  | "away"
  /** The server takes the connection and says nothing. */
  | "silent";

function setUpWords(setUpAs: SetUpAs) {
  if (setUpAs.kind === "household") return "Set up as a household device.";
  return setUpAs.personName
    ? `Set up for ${setUpAs.personName}.`
    : "Set up as a personal device.";
}

/**
 * The first screen of a browser that is set up, until the app's own screens take
 * its place. Before that is known it says only that it connects.
 */
export function FirstScreen(props: {
  householdName?: string;
  connection: Connection;
  setUpAs?: SetUpAs;
  onTryAgain: () => void;
  /** Left out while there is nothing to set. */
  onOpenSettings?: () => void;
}) {
  const { connection, setUpAs } = props;
  return (
    <main className="flex min-h-[100dvh] flex-col items-center justify-center gap-4 p-6 text-center">
      <img src={logo.icon} alt="" width={72} height={72} />
      <h1 className="type-title">{props.householdName ?? "Heem"}</h1>
      {setUpAs ? (
        <p className="type-body m-[0] text-text">{setUpWords(setUpAs)}</p>
      ) : null}
      {connection === "away" || connection === "silent" ? (
        <OutOfReachBanner onTryAgain={props.onTryAgain} />
      ) : (
        <p className="type-body m-[0] text-text-2" role="status">
          {connection === "connecting" ? "Connecting…" : "Connected."}
        </p>
      )}
      {props.onOpenSettings ? (
        <Button onClick={props.onOpenSettings}>Settings</Button>
      ) : null}
    </main>
  );
}

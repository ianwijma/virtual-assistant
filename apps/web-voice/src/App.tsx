import { logo } from "@heem/assets/logo";
import type { Bridge, Messages } from "@heem/bridge";
import type { SavedCopyOpenFailure } from "@heem/bridge/saved-copy-worker";
import { OutOfReachBanner } from "@heem/ui";
import { useEffect, useRef, useState } from "react";

/** How long the first welcome may take, as in the admin panel. */
export const START_WAIT_MS = 15_000;

/**
 * `broken`: the core does not run or hangs, so only loading the page again
 * helps.
 */
type Connection = "connecting" | "connected" | "away" | "broken";

/**
 * The web app before it can be set up: it says whether it reaches its server.
 * The core connects by itself, and again after the connection was lost.
 */
export function App({
  open,
  reload,
}: {
  open: (
    onBroken: () => void,
    onOpenFailed: (failure: SavedCopyOpenFailure) => void,
  ) => Promise<Bridge>;
  reload: () => void;
}) {
  const [householdName, setHouseholdName] = useState<string>();
  const [connection, setConnection] = useState<Connection>("connecting");
  const opened = useRef<Bridge>(undefined);

  // `open` is called once, for as long as the page lives.
  const [start] = useState(() => open);
  useEffect(() => {
    let isGone = false;
    const breakDown = () => {
      if (!isGone) setConnection("broken");
    };
    // A saved copy that cannot be opened is shown as any other broken core,
    // whatever the reason.
    start(breakDown, breakDown).then((bridge) => {
      if (isGone) {
        bridge.close();
        return;
      }
      opened.current = bridge;
      // One listener for both, so they are heard in the order they came.
      bridge.subscribe(({ type, body }) => {
        if (type === "session.welcome") {
          setHouseholdName(
            (body as Messages["session.welcome"]).household_name,
          );
          setConnection("connected");
        } else if (type === "session.connect_failed") setConnection("away");
      });
    }, breakDown);
    // A server that takes the connection and then says nothing.
    const deadline = setTimeout(
      () => setConnection((now) => (now === "connecting" ? "broken" : now)),
      START_WAIT_MS,
    );
    return () => {
      isGone = true;
      clearTimeout(deadline);
      opened.current?.close();
    };
  }, [start]);

  const tryAgain = () => {
    if (connection === "broken") reload();
    else {
      opened.current?.send("session.connect", {
        address: window.location.host,
      });
    }
  };

  return (
    <main className="flex min-h-[100dvh] flex-col items-center justify-center gap-4 p-4 text-center">
      <img src={logo.icon} alt="" width={72} height={72} />
      <h1 className="type-title">{householdName ?? "Heem"}</h1>
      {connection === "away" || connection === "broken" ? (
        <OutOfReachBanner onTryAgain={tryAgain} />
      ) : (
        <p className="type-body text-text-2" role="status">
          {connection === "connecting" ? "Connecting…" : "Connected."}
        </p>
      )}
    </main>
  );
}

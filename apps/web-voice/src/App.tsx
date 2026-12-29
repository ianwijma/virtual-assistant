import { logo } from "@heem/assets/logo";
import type { Bridge, Messages } from "@heem/bridge";
import type { SavedCopyOpenFailure } from "@heem/bridge/saved-copy-worker";
import { Button, OutOfReachBanner } from "@heem/ui";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { followPage, type TabPlace } from "./tabPlace";

/** How long the first welcome may take, as in the admin panel. */
export const START_WAIT_MS = 15_000;

/** One message in the middle of the page. */
const PAGE =
  "flex min-h-[100dvh] flex-col items-center justify-center gap-4 p-4 text-center";

/**
 * `broken`: the core does not run or hangs, so only loading the page again
 * helps.
 */
type Connection = "connecting" | "connected" | "away" | "broken";

type Open = (
  onBroken: () => void,
  onOpenFailed: (failure: SavedCopyOpenFailure) => void,
) => Promise<Bridge>;

/**
 * The web app, in the one tab of the browser that has its place. No core starts
 * in another tab.
 */
export function App({
  place,
  open,
  reload,
}: {
  place: TabPlace;
  open: Open;
  reload: () => void;
}) {
  const where = useSyncExternalStore(place.subscribe, place.get);
  useEffect(() => followPage(place), [place]);

  if (where.at === "asking") return null;
  if (where.at === "elsewhere") {
    return <OpenElsewhere onUseHere={place.takeHere} />;
  }
  return (
    // Hidden and not removed, so the core and what the page holds stay.
    <div className={where.isSure ? undefined : "invisible"}>
      <Home
        key={where.turn}
        turn={where.turn}
        place={place}
        open={open}
        reload={reload}
      />
    </div>
  );
}

/** What a tab without the place says. */
function OpenElsewhere({ onUseHere }: { onUseHere: () => void }) {
  return (
    <main className={PAGE}>
      <img src={logo.icon} alt="" width={72} height={72} />
      <h1 className="type-title text-balance">Heem is open in another tab</h1>
      <Button kind="primary" size="large" onClick={onUseHere}>
        Use here
      </Button>
    </main>
  );
}

/**
 * The web app before it can be set up: it says whether it reaches its server.
 * The core connects by itself, and again after the connection was lost. Removing
 * it closes the bridge, which ends the core.
 */
function Home({
  turn,
  place,
  open,
  reload,
}: {
  turn: number;
  place: TabPlace;
  open: Open;
  reload: () => void;
}) {
  const [householdName, setHouseholdName] = useState<string>();
  const [connection, setConnection] = useState<Connection>("connecting");
  const opened = useRef<Bridge>(undefined);

  // `open` is called once, for as long as this core lives.
  const [start] = useState(() => open);
  useEffect(() => {
    let isDone = false;
    // For good: a closed bridge is not heard any more and sends nothing more.
    // False when it was closed before.
    const end = () => {
      if (isDone) return false;
      isDone = true;
      opened.current?.close();
      return true;
    };
    const breakDown = () => {
      if (!end()) return;
      place.free(turn);
      setConnection("broken");
    };
    // The place says what comes next: a new core here, or the other tab.
    const copyTaken = () => {
      if (end()) place.lost(turn);
    };
    // Any other copy that cannot be opened is shown as a broken core, whatever
    // the reason.
    const openFailed = ({ reason }: SavedCopyOpenFailure) => {
      if (reason === "place_taken") copyTaken();
      else breakDown();
    };
    start(breakDown, openFailed).then((bridge) => {
      if (isDone) {
        bridge.close();
        return;
      }
      opened.current = bridge;
      // One listener for all, so they are heard in the order they came.
      bridge.subscribe(({ type, body }) => {
        if (type === "session.welcome") {
          setHouseholdName(
            (body as Messages["session.welcome"]).household_name,
          );
          setConnection("connected");
        } else if (type === "session.connect_failed") setConnection("away");
        else if (
          type === "device_copy.save_failed" &&
          (body as Messages["device_copy.save_failed"]).reason === "place_taken"
        ) {
          copyTaken();
        }
      });
    }, breakDown);
    // A server that takes the connection and then says nothing.
    const deadline = setTimeout(
      () => setConnection((now) => (now === "connecting" ? "broken" : now)),
      START_WAIT_MS,
    );
    return () => {
      clearTimeout(deadline);
      end();
    };
  }, [start, place, turn]);

  const tryAgain = () => {
    if (connection === "broken") reload();
    else {
      opened.current?.send("session.connect", {
        address: window.location.host,
      });
    }
  };

  return (
    <main className={PAGE}>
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

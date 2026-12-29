import { logo } from "@heem/assets/logo";
import type { Bridge } from "@heem/bridge";
import { onWelcome } from "@heem/screens";
import { OutOfReachBanner } from "@heem/ui";
import { useEffect, useState } from "react";

/**
 * The web app before it can be set up: it says whether it reaches its server.
 * The core connects by itself, and again after the connection was lost.
 */
export function App({ bridge }: { bridge: Bridge }) {
  const [householdName, setHouseholdName] = useState<string>();
  const [away, setAway] = useState(false);

  useEffect(() => {
    const stops = [
      onWelcome(bridge, (welcome) => {
        setHouseholdName(welcome.household_name);
        setAway(false);
      }),
      bridge.on("session.connect_failed", () => setAway(true)),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  return (
    <main className="flex min-h-[100dvh] flex-col items-center justify-center gap-4 p-4 text-center">
      <img src={logo.icon} alt="" width={72} height={72} />
      <h1 className="type-title">{householdName ?? "Heem"}</h1>
      {away ? (
        <OutOfReachBanner
          onTryAgain={() =>
            bridge.send("session.connect", { address: window.location.host })
          }
        />
      ) : (
        <p className="type-body text-text-2" role="status">
          {householdName === undefined ? "Connecting…" : "Connected."}
        </p>
      )}
    </main>
  );
}

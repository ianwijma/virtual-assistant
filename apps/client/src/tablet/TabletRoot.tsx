import type { Bridge } from "@heem/bridge";
import { IdleScreen } from "@heem/screens";
import { useCallback, useEffect, useRef, useState } from "react";
import { AssistantFigure } from "../screens/AssistantFigure";
import { DesktopScreens } from "../screens/DesktopScreens";
import { useSession } from "../screens/useSession";
import { enterKiosk } from "./kiosk";
import { TabletSpeakerChip } from "./TabletSpeakerChip";
import { useGlanceBars } from "./useGlanceBars";
import { useNightSettings } from "./useNightSettings";
import { useSpeakerChip } from "./useSpeakerChip";
import { useWallpaper } from "./useWallpaper";

/**
 * How long the areas stay with no touch and no conversation before the idle
 * screen returns. 60 s is a suggestion: it waits for the owner's answer
 * (docs/open-questions.md, "To confirm" 4). Change it here only.
 */
export const AREAS_RETURN_TO_IDLE_MS = 60_000;

type TabletMode = "idle" | "areas" | "conversation";

/**
 * The household tablet's screens: the idle screen, the areas after a touch,
 * and the conversation while the assistant is in one.
 */
export function TabletRoot({ bridge }: { bridge: Bridge }) {
  const [mode, setMode] = useState<TabletMode>("idle");
  useEffect(() => enterKiosk(), []);
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  // A conversation opens with the voice and closes with `voice.closed`.
  useEffect(() => {
    const stops = [
      bridge.on("voice.state", (body) => {
        if (body.state !== "idle" && body.state !== "ringing")
          setMode("conversation");
      }),
      bridge.on("voice.closed", () => setMode("idle")),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  // The areas go back to the idle screen when nobody touches them.
  const returnTimer = useRef<number | undefined>(undefined);
  const armReturn = useCallback(() => {
    window.clearTimeout(returnTimer.current);
    returnTimer.current = window.setTimeout(
      () => setMode((current) => (current === "areas" ? "idle" : current)),
      AREAS_RETURN_TO_IDLE_MS,
    );
  }, []);
  useEffect(() => {
    if (mode === "areas") armReturn();
    else window.clearTimeout(returnTimer.current);
    return () => window.clearTimeout(returnTimer.current);
  }, [mode, armReturn]);

  const session = useSession(bridge);
  const glanceBars = useGlanceBars(bridge, now);
  const night = useNightSettings(bridge, now);
  const wallpaper = useWallpaper(bridge);
  const { chip, reportWrongMatch } = useSpeakerChip(bridge);

  if (mode === "idle") {
    return (
      <IdleScreen
        wallpaperUrl={wallpaper.url}
        now={now}
        bars={glanceBars}
        figure={
          <AssistantFigure
            bridge={bridge}
            assistantId={session.assistantId ?? ""}
          />
        }
        darkness={night.darkness}
        nightScreen={night.nightScreen}
        onTouch={() => setMode("areas")}
      />
    );
  }
  return (
    // A touch anywhere in the areas starts the wait again.
    <div className="h-dvh w-full" onPointerDownCapture={armReturn}>
      <DesktopScreens
        key={mode}
        bridge={bridge}
        wakeHintShown={false}
        startArea={mode === "conversation" ? "assistant" : "overview"}
        speakerChip={
          mode === "conversation" && chip ? (
            <TabletSpeakerChip chip={chip} onWrongMatch={reportWrongMatch} />
          ) : undefined
        }
      />
    </div>
  );
}

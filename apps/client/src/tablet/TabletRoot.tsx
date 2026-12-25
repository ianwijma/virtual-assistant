import type { Bridge, ComposedCard } from "@heem/bridge";
import { AwayFrame, IdleScreen } from "@heem/screens";
import type { MediaPlayback } from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { AssistantFigure } from "../screens/AssistantFigure";
import { DesktopScreens } from "../screens/DesktopScreens";
import { useShownAssistant } from "../screens/useShownAssistant";
import { deviceForm } from "../setup/device-form";
import { LeaveKioskSheet } from "./LeaveKioskSheet";
import type { TabletAccent } from "./TabletAccentPage";
import type { TabletReset } from "./TabletAdminSection";
import { TabletSettings } from "./TabletSettings";
import { TabletSpeakerChip } from "./TabletSpeakerChip";
import { useComfortSettings } from "./useComfortSettings";
import { useFullScreen } from "./useFullScreen";
import { useGlanceBars } from "./useGlanceBars";
import { useKioskMode } from "./useKioskMode";
import { useNightSettings } from "./useNightSettings";
import {
  accentNameOf,
  ownAccentStyleOf,
  useSpeakerChip,
} from "./useSpeakerChip";
import { useTopEdgeSwipe } from "./useTopEdgeSwipe";
import { useWallpaper } from "./useWallpaper";

/**
 * How long the areas stay with no touch and no conversation before the idle
 * screen returns. 60 s is a suggestion: it waits for the owner's answer
 * (docs/open-questions.md, "To confirm" 4). Change it here only.
 */
export const AREAS_RETURN_TO_IDLE_MS = 60_000;

/**
 * The same, while the sheet "For an admin" is open: the admin has to wait for
 * the mail and read it. As long as the mailed code works.
 */
export const ADMIN_SHEET_RETURN_TO_IDLE_MS = 10 * 60_000;

/**
 * How long a conversation stays idle before the idle screen returns, when the
 * server has not sent `voice.closed`. Just over the server's default close
 * after silence (30 s). A workaround: it waits for the "To confirm" question
 * on `voice.closed` after silence (docs/open-questions.md), and goes when the
 * server sends `voice.closed` then.
 */
export const CONVERSATION_QUIET_RETURN_MS = 35_000;

/** The idle screen, or the areas after a touch. */
type TabletMode = "idle" | "areas";

/**
 * The household tablet's screens: the idle screen, the areas after a touch,
 * and the conversation while the assistant is in one. The conversation is
 * state beside the mode, not another screen: the areas stay mounted, so a
 * call that a button started keeps its controls.
 */
export function TabletRoot({
  bridge,
  playback,
  onCard,
  reset,
  accent,
}: {
  bridge: Bridge;
  /** What "Reset this app" and "Sign out" in the settings need. */
  reset: TabletReset;
  /** What the accent's page in the settings needs. */
  accent: TabletAccent;
  /** The one playback of the app, kept above every page. */
  playback: MediaPlayback;
  /** Called for each card that arrives. */
  onCard: (composed: ComposedCard) => void;
}) {
  const [mode, setMode] = useState<TabletMode>("idle");
  const [conversationOpen, setConversationOpen] = useState(false);
  const conversationOpenRef = useRef(false);
  conversationOpenRef.current = conversationOpen;
  // The id of the `call.start` of the call that a button started, while it is
  // on. It lives here, not in the areas, which are unmounted while the idle
  // screen shows.
  const buttonCall = useRef<number | undefined>(undefined);
  const setButtonCall = useCallback((callStart: number | undefined) => {
    buttonCall.current = callStart;
  }, []);
  // The tablet's own settings, over the areas.
  const [settingsOpen, setSettingsOpen] = useState(false);
  // The place in the settings for the folded call.
  const [callPlace, setCallPlace] = useState<HTMLElement | null>(null);
  // The small playing row was touched: back to the player's card in Chat.
  const [areaRequest, setAreaRequest] = useState<{ key: string; at: number }>();
  const openPlayer = (playerId: string) => {
    playback.showCard(playerId);
    setAreaRequest({ key: "chat", at: Date.now() });
  };
  // A household computer is full screen, and has no kiosk mode to leave.
  const computer = deviceForm() === "desktop";
  useFullScreen(computer);
  const kioskMode = useKioskMode(bridge, !computer);
  // A swipe down from the top edge asks an admin to confirm leaving kiosk mode.
  const [leaving, setLeaving] = useState(false);
  const openLeaving = useCallback(() => setLeaving(true), []);
  useTopEdgeSwipe(computer || !kioskMode ? undefined : openLeaving);
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  // A conversation opens with the voice and closes with `voice.closed`. The
  // server does not send `voice.closed` when the conversation closes after its
  // silence (only for End and for a closing answer), so a conversation that
  // stays idle for a little longer than that silence (30 s by default) is taken
  // as closed: the idle screen returns.
  useEffect(() => {
    let quiet: number | undefined;
    const stops = [
      bridge.on("voice.state", (body) => {
        window.clearTimeout(quiet);
        // A call a button started stays open, quiet or not: it ends with End
        // or `voice.closed`. A typed turn in it also sends `idle`.
        if (body.state === "idle" && buttonCall.current !== undefined) {
          setConversationOpen(true);
        } else if (body.state === "idle" && conversationOpenRef.current) {
          // Only a conversation that is open goes quiet: an `idle` with none
          // open (the state at connect) must not send the areas, or the
          // settings, back to the idle screen.
          quiet = window.setTimeout(() => {
            setConversationOpen(false);
            setMode("idle");
          }, CONVERSATION_QUIET_RETURN_MS);
        } else if (body.state !== "ringing") {
          setConversationOpen(true);
        }
      }),
      bridge.on("voice.closed", (_, envelope) => {
        // Not of the call that is on: a typed turn in it, or an earlier call.
        if (
          buttonCall.current !== undefined &&
          envelope.re !== buttonCall.current
        )
          return;
        window.clearTimeout(quiet);
        setConversationOpen(false);
        setMode("idle");
      }),
      // The session is lost: the conversation is lost with it.
      bridge.on("session.connect_failed", () => {
        window.clearTimeout(quiet);
        setConversationOpen(false);
      }),
    ];
    return () => {
      window.clearTimeout(quiet);
      for (const stop of stops) stop();
    };
  }, [bridge]);

  // The areas go back to the idle screen when nobody touches them.
  const returnTimer = useRef<number | undefined>(undefined);
  const returnAfterMs = useRef(AREAS_RETURN_TO_IDLE_MS);
  const armReturn = useCallback(() => {
    window.clearTimeout(returnTimer.current);
    returnTimer.current = window.setTimeout(
      () => setMode((current) => (current === "areas" ? "idle" : current)),
      returnAfterMs.current,
    );
  }, []);
  const onAdminSheetOpenChange = useCallback(
    (open: boolean) => {
      returnAfterMs.current = open
        ? ADMIN_SHEET_RETURN_TO_IDLE_MS
        : AREAS_RETURN_TO_IDLE_MS;
      armReturn();
    },
    [armReturn],
  );
  useEffect(() => {
    if (mode === "areas") armReturn();
    else window.clearTimeout(returnTimer.current);
    return () => window.clearTimeout(returnTimer.current);
  }, [mode, armReturn]);

  const glanceBars = useGlanceBars(bridge, now);
  const night = useNightSettings(bridge, now);
  const comfort = useComfortSettings(bridge);
  const wallpaper = useWallpaper(bridge);
  const { chip, reportWrongMatch, clearChip } = useSpeakerChip(bridge);
  // The chip belongs to one conversation. It goes when the conversation ends
  // by any way: `voice.closed`, the 35 s fallback or the loss of the session.
  // A refused later voice does not end it, so the chip stays through that.
  useEffect(() => {
    if (!conversationOpen) clearChip();
  }, [conversationOpen, clearChip]);

  const screenShown = mode !== "idle" || conversationOpen;
  // The settings go with the areas, and so does the way back to the player.
  useEffect(() => {
    if (screenShown) return;
    setSettingsOpen(false);
    setAreaRequest(undefined);
  }, [screenShown]);
  // The figure on the idle screen: the one picked last, by a touch on the dots
  // or from the menu on the name, also after a restart. The figure does not
  // change by itself: no setting for that exists on the client yet.
  const { assistantId, assistants, pick } = useShownAssistant(bridge);
  const activeIndex = Math.max(
    0,
    assistants.findIndex((entry) => entry.assistantId === assistantId),
  );
  const screen = !screenShown ? (
    <IdleScreen
      wallpaperUrl={wallpaper.url}
      now={now}
      bars={glanceBars}
      figure={
        <AssistantFigure bridge={bridge} assistantId={assistantId ?? ""} />
      }
      assistants={assistants.map((entry) => ({ name: entry.name }))}
      activeAssistant={activeIndex}
      onSelectAssistant={(index) => {
        const picked = assistants[index];
        if (picked) pick(picked.assistantId);
      }}
      darkness={night.darkness}
      nightScreen={night.nightScreen}
      onTouch={() => setMode("areas")}
    />
  ) : (
    // A touch anywhere in the areas starts the wait again.
    <div
      className="h-full w-full"
      onPointerDownCapture={armReturn}
      onChangeCapture={armReturn}
      onInputCapture={armReturn}
      onFocusCapture={armReturn}
      onKeyDownCapture={armReturn}
    >
      <DesktopScreens
        bridge={bridge}
        wakeHintShown={false}
        householdDevice
        onButtonCallChange={setButtonCall}
        chatTextSize={comfort.chatTextSize}
        conversationOpen={conversationOpen}
        onOpenSettings={() => setSettingsOpen(true)}
        enrolmentApp="phone"
        playback={playback}
        onCard={onCard}
        onOpenPlayer={openPlayer}
        covered={settingsOpen}
        coveredCallPlace={callPlace}
        onUncover={() => setSettingsOpen(false)}
        areaRequest={areaRequest}
        startArea={conversationOpen ? "assistant" : "overview"}
        speakerChip={
          conversationOpen && chip ? (
            <TabletSpeakerChip chip={chip} onWrongMatch={reportWrongMatch} />
          ) : undefined
        }
      />
    </div>
  );
  // The person's accent holds until the conversation ends: the class is
  // dropped then and the device's accent shows again.
  const personAccent =
    conversationOpen && chip?.kind === "person"
      ? accentNameOf(chip.accent)
      : undefined;
  const ownAccentStyle =
    conversationOpen && chip?.kind === "person"
      ? ownAccentStyleOf(chip.accent)
      : undefined;
  return (
    // While home cannot be reached its bar lies across the top of everything.
    <AwayFrame bridge={bridge}>
      <div
        className={`relative h-full w-full ${personAccent ? `accent-${personAccent}` : ""}`}
        style={ownAccentStyle}
      >
        {screen}
        {settingsOpen && screenShown ? (
          <div
            // The settings are as high as the window by themselves: here they
            // take the room under the bar, inside the system bars and cutouts.
            className="absolute inset-[0] z-20 flex flex-col bg-bg pt-[var(--safe-top,0px)] pr-[var(--safe-right,0px)] pb-[var(--safe-bottom,0px)] pl-[var(--safe-left,0px)] text-text"
            onPointerDownCapture={armReturn}
            onChangeCapture={armReturn}
            onInputCapture={armReturn}
            onFocusCapture={armReturn}
            onKeyDownCapture={armReturn}
          >
            <div className="min-h-[0] flex-1 [&>*]:h-full!">
              <TabletSettings
                bridge={bridge}
                reset={reset}
                accent={accent}
                onAdminSheetOpenChange={onAdminSheetOpenChange}
                onClose={() => setSettingsOpen(false)}
              />
            </div>
            {conversationOpen ? (
              <div ref={setCallPlace} className="flex-none p-3" />
            ) : null}
          </div>
        ) : null}
        {computer ? null : (
          <LeaveKioskSheet
            open={leaving}
            bridge={bridge}
            signedIn={reset.signedIn}
            onClose={() => setLeaving(false)}
          />
        )}
      </div>
    </AwayFrame>
  );
}

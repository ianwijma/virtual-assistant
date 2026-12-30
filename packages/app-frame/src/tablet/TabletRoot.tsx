import type { Bridge, ComposedCard } from "@heem/bridge";
import { AwayFrame, IdleScreen, shownDarkness } from "@heem/screens";
import { type MediaPlayback, sheetsHoldInput } from "@heem/ui";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { usePlatform } from "../platform/PlatformProvider";
import { AssistantFigure } from "../screens/AssistantFigure";
import {
  DesktopScreens,
  type DesktopScreensProps,
} from "../screens/DesktopScreens";
import { useShownAssistant } from "../screens/useShownAssistant";
import { type ListeningStatus, microphoneMissingWords } from "../settings";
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
  listeningNow,
  soundOfCall,
  callNotice,
  wakeWordNotice,
  idleNotice,
  newerPageNotice,
  readyNotice,
  opensWithoutHome,
  onReachHome,
  onHoldsWordsChange,
  isAskingToLeave = false,
}: Pick<
  DesktopScreensProps,
  | "callNotice"
  | "newerPageNotice"
  | "readyNotice"
  | "onReachHome"
  | "onHoldsWordsChange"
> & {
  bridge: Bridge;
  /**
   * Why the wake word is not heard, across the top of the idle screen, the areas
   * and the settings alike.
   */
  wakeWordNotice?: ReactNode;
  /** What else there is to say, there on the idle screen only. */
  idleNotice?: ReactNode;
  /** This page opens without home, which the settings then say. */
  opensWithoutHome?: boolean;
  /**
   * A question about words in Chat is open. The areas stay until it is answered:
   * the idle screen would drop the words.
   */
  isAskingToLeave?: boolean;
  /** Whether a household computer hears. A tablet does not tell the page. */
  listeningNow?: ListeningStatus;
  /** What of the sound does not work in a call, where the app around it knows. */
  soundOfCall?: DesktopScreensProps["listeningNow"];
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
  const isAskingNow = useRef(isAskingToLeave);
  isAskingNow.current = isAskingToLeave;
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
  const { kiosk } = usePlatform();
  const kioskMode = useKioskMode(bridge, !computer);
  // A swipe down from the top edge asks an admin to confirm leaving kiosk mode.
  const [leaving, setLeaving] = useState(false);
  const openLeaving = useCallback(() => setLeaving(true), []);
  useTopEdgeSwipe(computer || !kiosk || !kioskMode ? undefined : openLeaving);
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  // A conversation opens with the voice and closes with `voice.closed`, which
  // the server sends however it ends. An answer stays on the screen until then,
  // also while the voice is idle.
  useEffect(() => {
    const stops = [
      bridge.on("voice.state", (body) => {
        // An `idle` opens nothing: it is also the state at connect. A typed
        // turn in a call a button started sends it too, and the call is on.
        if (body.state === "idle" && buttonCall.current === undefined) return;
        if (body.state !== "ringing") setConversationOpen(true);
      }),
      bridge.on("voice.closed", (_, envelope) => {
        // Not of the call that is on: a typed turn in it, or an earlier call.
        if (
          buttonCall.current !== undefined &&
          envelope.re !== buttonCall.current
        )
          return;
        // With no conversation on the screen there is nothing to leave: the
        // areas, or the settings, that somebody uses stay.
        if (!conversationOpenRef.current) return;
        setConversationOpen(false);
        // Words that are not saved stay on the screen: see `armReturn`.
        const staysOpen = sheetsHoldInput() || isAskingNow.current;
        setMode(staysOpen ? "areas" : "idle");
      }),
      // The session is lost: the conversation is lost with it.
      bridge.on("session.connect_failed", () => {
        setConversationOpen(false);
        if (isAskingNow.current) setMode("areas");
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  // The areas go back to the idle screen when nobody touches them. Not while a
  // sheet holds words that are not saved: nobody is there to answer the
  // question, so the sheet waits for them.
  const returnTimer = useRef<number | undefined>(undefined);
  const returnAfterMs = useRef(AREAS_RETURN_TO_IDLE_MS);
  const armReturn = useCallback(() => {
    window.clearTimeout(returnTimer.current);
    returnTimer.current = window.setTimeout(() => {
      if (sheetsHoldInput() || isAskingNow.current) armReturn();
      else setMode((current) => (current === "areas" ? "idle" : current));
    }, returnAfterMs.current);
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
  // by any way: `voice.closed` or the loss of the session.
  // A refused later voice does not end it, so the chip stays through that.
  useEffect(() => {
    if (!conversationOpen) clearChip();
  }, [conversationOpen, clearChip]);

  const screenShown = mode !== "idle" || conversationOpen;
  // The touch that is going on began on the bar across the top. It ends with its
  // click, wherever that lands, and a key is another gesture.
  const isOnNotice = useRef(false);
  useEffect(() => {
    const end = () => {
      isOnNotice.current = false;
    };
    // On the window, so after the click did what it does.
    window.addEventListener("click", end);
    window.addEventListener("keydown", end, true);
    return () => {
      window.removeEventListener("click", end);
      window.removeEventListener("keydown", end, true);
    };
  }, []);
  // The areas have a bar of their own then: one at a time.
  const [isCallNoticeShown, setIsCallNoticeShown] = useState(false);
  const notice = isCallNoticeShown
    ? undefined
    : (newerPageNotice ??
      wakeWordNotice ??
      (screenShown ? undefined : idleNotice) ??
      readyNotice);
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
      figure={(rest) => (
        <AssistantFigure
          bridge={bridge}
          assistantId={assistantId ?? ""}
          rest={rest}
        />
      )}
      assistants={assistants.map((entry) => ({ name: entry.name }))}
      activeAssistant={activeIndex}
      onSelectAssistant={(index) => {
        const picked = assistants[index];
        if (picked) pick(picked.assistantId);
      }}
      darkness={night.darkness}
      night={night.isNight}
      nightScreen={night.nightScreen}
      onTouch={() => {
        // The bar went during the touch on it, and this lay under the finger.
        if (!isOnNotice.current) setMode("areas");
      }}
      fault={
        listeningNow?.microphoneMissing ? microphoneMissingWords : undefined
      }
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
        listeningNow={soundOfCall ?? listeningNow}
        callNotice={callNotice}
        onCallNoticeChange={setIsCallNoticeShown}
        onHoldsWordsChange={onHoldsWordsChange}
        onReachHome={onReachHome}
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
    <AwayFrame
      bridge={bridge}
      onReachHome={onReachHome}
      notice={
        notice && (
          <div
            onPointerDown={() => {
              isOnNotice.current = true;
            }}
          >
            {notice}
          </div>
        )
      }
      noticeDarkness={
        screenShown ? "day" : shownDarkness(night.darkness, night.nightScreen)
      }
    >
      <div
        onPointerDownCapture={() => {
          isOnNotice.current = false;
        }}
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
                opensWithoutHome={opensWithoutHome}
                onAdminSheetOpenChange={onAdminSheetOpenChange}
                onClose={() => setSettingsOpen(false)}
              />
            </div>
            {conversationOpen ? (
              <div ref={setCallPlace} className="flex-none p-3" />
            ) : null}
          </div>
        ) : null}
        {computer || !kiosk ? null : (
          <LeaveKioskSheet
            kiosk={kiosk}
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

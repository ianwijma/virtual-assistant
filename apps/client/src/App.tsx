import { Monitor } from "@heem/assets/icons";
import {
  createResetRunner,
  useHeemVersions,
  watchQuietState,
} from "@heem/screens";
import {
  type AllAreasLink,
  dropSheets,
  leaveSheets,
  PlayingRow,
  useMusicPlayer,
  useSheetIsOpen,
} from "@heem/ui";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useShownAccent } from "./accent/useShownAccent";
import {
  assistantApart,
  fakeAssistantWindowApi,
  openAssistantWindow,
  tauriAssistantWindowApi,
} from "./assistantWindow/assistantWindow";
import { openBridge } from "./bridge";
import { watchAssignedAssistant } from "./chat/conversation";
import { windowPeer } from "./chat/windowPeer";
import { devNotificationFeed } from "./devFeed";
import {
  openAppSettings,
  tauriEnrolmentRecorder,
} from "./enrolment/tauriEnrolment";
import { useVoiceRecorded } from "./enrolment/useVoiceRecorded";
import {
  areasInLauncher,
  onLauncherCommand,
  openLauncherAfterSetUp,
} from "./launcher/launcherHost";
import { useWindowPlayback } from "./media/useWindowPlayback";
import { createNotificationHub } from "./notificationHub";
import {
  cardsApart,
  NotificationCards,
  type NotificationFeed,
  openCardList,
  playNotificationSound,
  playSentItemSound,
  useCardSurroundings,
  useNotificationCards,
  useRingingTimers,
  useSentItems,
  useSignInEnded,
  useTalkWhileMuted,
  useTimersInSight,
} from "./notifications";
import {
  backStep,
  isPhone,
  openAdminPanel,
  pressEscape,
  reportOfNotification,
  useBackButton,
  useOpeningScreen,
  watchTappedNotification,
} from "./phone";
import { DesktopScreens } from "./screens";
import { watchVoiceState } from "./screens/lastVoiceState";
import { sidePersonOf } from "./screens/sidePerson";
import { usePeople } from "./screens/usePeople";
import { useSession, watchSession } from "./screens/useSession";
import {
  bridgeSettingsStore,
  commandKeysFromUrl,
  fakeCardTextApi,
  fakeCommandKeysApi,
  fakeListeningApi,
  fakeMicrophoneApi,
  fakePhoneSettingsApi,
  fakeResetApi,
  personOfDevice,
  previewFromUrl,
  type SettingsLeaveGate,
  type SettingsStore,
  SettingsView,
  tauriCardTextApi,
  tauriCommandKeysApi,
  tauriListeningApi,
  tauriMicrophoneApi,
  tauriPhoneSettingsApi,
  tauriResetApi,
  useHouseholdDevices,
  useListeningNow,
  useMicrophoneMute,
} from "./settings";
import { closedWindow } from "./settings/closedWindow";
import { deviceForm } from "./setup/device-form";
import { followSession, voiceStepDoneLocation } from "./setup/followSession";
import { SetupScreen } from "./setup/SetupScreen";
import { TabletRoot } from "./tablet/TabletRoot";

type Screen = "setup" | "main" | "settings";

// One bridge for the whole run of the app.
const bridge = openBridge();
// The server names the assistants right after the grant, before the main
// screens exist, so listen from the start.
watchAssignedAssistant(bridge);

// No Tauri around: a browser with the mock.
const inMock = !("__TAURI_INTERNALS__" in window);
// The Tauri app on an Android phone: it has its own opening screen, back
// button and admin link.
const phone = isPhone();
// The desktop's own notification sound, for a delivery shown for the first
// time. The phone plays its own in Kotlin; a browser has none.
const desktopNotificationSound =
  !phone && !inMock ? playNotificationSound : undefined;
// The person's browser. The desktop opens it itself: the opener plugin is the
// phone's only (see `open_page.rs`).
const openBrowser = (url: string): Promise<void> =>
  phone ? openUrl(url) : invoke("open_page", { url });
// How long a touch on a report's notification waits for the server.
const REPORT_WAIT_MS = 60_000;
/** Opens a page of the admin panel, and gives why that failed. */
const openPanelPage = async (page: string) => {
  const result = await openAdminPanel(
    notificationHub.bridge,
    openBrowser,
    page,
  );
  return result.ok ? undefined : result.error;
};
// The admin adds a GitHub token on the admin panel's page "Feedback".
const addGithubToken = () => openPanelPage("feedback");
// What the assistants know about a person is on a page of the admin panel.
const openAboutYou = () => openPanelPage("about-you");
// One subscription to the notification messages feeds the card shelf and the
// Overview list, so a notification sent before the screens mount reaches both.
const notificationHub = createNotificationHub(bridge);
// A main window made again gets the latest session state at once, before the
// screens mount: the session facts listen from the start too. The screens get
// the hub's bridge, so the store is watched on that same one.
watchSession(notificationHub.bridge);
watchVoiceState(notificationHub.bridge);
watchQuietState(notificationHub.bridge);
// The feed of the cards this page draws. On a personal desktop the cards have a
// window of their own (CardsRoot), so there are none here. The fake feed is for
// a development build in a browser.
const noFeed: NotificationFeed = {
  onDelivered: () => () => {},
  onChanged: () => () => {},
  onRemoved: () => () => {},
  onConfirmed: () => () => {},
  onConnected: () => () => {},
  sendReceived: () => {},
};
const pageFeed =
  import.meta.env.DEV && inMock ? devNotificationFeed() : notificationHub.feed;
const feed = cardsApart ? noFeed : pageFeed;
// The listening setting: the desktop's commands, or a fake in a browser. In a
// browser `?listening=set` and the like start in a state of the design.
const listeningPreview =
  import.meta.env.DEV && inMock ? previewFromUrl(location.search) : undefined;
const listeningApi =
  import.meta.env.DEV && inMock
    ? fakeListeningApi(listeningPreview?.status)
    : tauriListeningApi();
// The global keys of this computer. The phone has none.
const commandKeysApi = phone
  ? undefined
  : import.meta.env.DEV && inMock
    ? fakeCommandKeysApi(commandKeysFromUrl(location.search))
    : tauriCommandKeysApi();
const microphoneApi =
  import.meta.env.DEV && inMock ? fakeMicrophoneApi() : tauriMicrophoneApi();
// What the cards of this computer show while the screen is shared.
const cardTextApi = phone
  ? undefined
  : import.meta.env.DEV && inMock
    ? fakeCardTextApi()
    : tauriCardTextApi();
// What a phone or tablet keeps itself. A desktop has none of it.
const phoneSettingsApi = !phone
  ? undefined
  : import.meta.env.DEV && inMock
    ? fakePhoneSettingsApi()
    : tauriPhoneSettingsApi();
const resetApi =
  import.meta.env.DEV && inMock ? fakeResetApi() : tauriResetApi();
// One for the whole run, so leaving the settings loses nothing of a reset or a
// sign out.
const resetRunner = createResetRunner({
  bridge: notificationHub.bridge,
  begin: resetApi.begin,
  restart: resetApi.restart,
});
// The recorder of the page "Your voice" in the settings.
const enrolmentRecorder = tauriEnrolmentRecorder();
// `?settings=voice/listening` opens the Voice group.
const settingsGroupAtStart = new URLSearchParams(location.search)
  .get("settings")
  ?.split("/")[0];

// The assistant's own window, on a person's computer.
const assistantWindow = assistantApart
  ? { open: openAssistantWindow, peer: windowPeer("mirror") }
  : undefined;
const assistantWindowApi = assistantApart
  ? tauriAssistantWindowApi()
  : import.meta.env.DEV && inMock
    ? fakeAssistantWindowApi()
    : undefined;

// This device's id, from the server's welcome, or from the grant that registers
// it: the welcome before sign-in has none, and the grant is the one message
// that comes with the id when set-up ends.
const deviceOwner = new Promise<{ type: "device"; device: string }>(
  (resolve) => {
    const stopWelcome = bridge.on("session.welcome", (body) => {
      if (!body.device) return;
      stopWelcome();
      stopGranted();
      resolve({ type: "device", device: body.device });
    });
    const stopGranted = bridge.on("signin.granted", (body) => {
      stopWelcome();
      stopIdentity();
      stopGranted();
      resolve({ type: "device", device: body.device });
    });
    // Offline at start there is no welcome: the identity the device kept
    // names it until a live welcome or grant does.
    const stopIdentity = bridge.on("device_copy.identity", (body) => {
      if (!body.device_id) return;
      stopWelcome();
      stopIdentity();
      stopGranted();
      resolve({ type: "device", device: body.device_id });
    });
  },
);
const personOwner = personOfDevice(bridge);
bridge.send("device_copy.identity_read", {});

// The store of this device's settings: it reads and saves once the id is known.
const settingsStore = bridgeSettingsStore(bridge, deviceOwner, personOwner);

// `?area=` opens that area of the shared screens at start (a main window the
// launcher made again).
const areaAtStart =
  new URLSearchParams(location.search).get("area") ?? undefined;

// The launcher has the areas: this window is the set-up and the settings.
const onlySettings = areasInLauncher;
/**
 * Closes this window. A sign-out or a reset runs in its page: while it works the
 * window stays, for some seconds, and while it waits for home or for a restart
 * the window only goes out of sight. Closed for good, it would stay half done.
 */
const { close: closeWindow } = closedWindow(resetRunner, {
  close: (isBusy) => {
    invoke("main_window_close", { isBusy }).catch((error) =>
      console.warn("the window could not be closed", error),
    );
  },
  show: () => {
    invoke("main_window_show_again").catch((error) =>
      console.warn("the window could not come back", error),
    );
  },
});

/** `?view=settings` or `?view=main` opens that screen at start. */
function startScreen(): Screen {
  const view = new URLSearchParams(location.search).get("view");
  // This window has no areas then.
  if (view === "main" && onlySettings) return "setup";
  return view === "settings" || view === "main" ? view : "setup";
}

/** The set-up (five panes), then the shared screens. `walk` goes through the set-up by itself. */
export function App(props: { walk?: boolean }) {
  const walk = props.walk ?? false;
  const [screen, setScreen] = useState<Screen>(startScreen);
  // The desktop names the window after what it shows.
  useEffect(() => {
    if (inMock || phone) return;
    invoke("main_window_shows", { settings: screen === "settings" }).catch(
      (error) => console.warn("the window could not be named", error),
    );
  }, [screen]);
  // The screens to go back to, the last one on top. A window built straight
  // into the settings (by the launcher, for a paired person) goes back to the
  // main home, not to the set-up.
  const before = useRef<Screen[]>(screen === "settings" ? ["main"] : []);
  const goBack = () => {
    if (onlySettings) closeWindow();
    else setScreen(before.current.pop() ?? "setup");
  };
  const {
    cards,
    showCard,
    dismiss: dismissCard,
    clearCards,
    listOpen: cardListOpen,
    setListOpen,
    holdCards,
    cardsHeld,
  } = useNotificationCards(feed, desktopNotificationSound);
  // Goes up when a card of the assistant's area asks for the page "Your voice".
  const [yourVoiceRequest, setYourVoiceRequest] = useState(0);
  // Screens shown once stay mounted, so their state survives a visit elsewhere.
  // The shared screens mount from the start (hidden): they listen for the
  // session's welcome, which comes before the set-up ends.
  const [reached, setReached] = useState<ReadonlySet<Screen>>(
    () => new Set(onlySettings ? [screen] : [screen, "main"]),
  );
  // The set-up is over. Where the launcher has the areas it opens now, and this
  // window goes away.
  const openMain = () => {
    if (!onlySettings) return setScreen("main");
    bridge.send("session.page_location", { location: "main" });
    openLauncherAfterSetUp();
  };
  const openMainNow = useRef(openMain);
  openMainNow.current = openMain;
  if (!reached.has(screen)) {
    setReached(new Set([...reached, screen]));
  }

  const openSettings = () => {
    // A household device's settings are the household ones (TabletRoot).
    if (kiosk || screen === "settings") return;
    leaveSheets(() => {
      before.current.push(screen);
      setScreen("settings");
    });
  };

  // The launcher is a window of its own. What it opens here (an area, the
  // settings) comes as a command; the desktop has brought this window forward.
  const screenNow = useRef(screen);
  screenNow.current = screen;
  const openSettingsNow = useRef(openSettings);
  openSettingsNow.current = openSettings;
  // The settings' leave gate (decision 1965): while the page "Your voice"
  // records, every way out of the settings asks "Stop recording?" first.
  // `then` runs at once, or after "Stop"; "Keep recording" drops it and runs
  // `onDropped`. True when the request waits for that answer.
  const leaveGate = useRef<SettingsLeaveGate>(null);
  const leaveSettingsThen = (then: () => void, onDropped?: () => void) => {
    if (screenNow.current === "settings" && leaveGate.current)
      return leaveGate.current.requestLeave(then, onDropped);
    then();
    return false;
  };
  const leaveSettingsThenNow = useRef(leaveSettingsThen);
  leaveSettingsThenNow.current = leaveSettingsThen;
  const [areaRequest, setAreaRequest] = useState<{ key: string; at: number }>();
  useEffect(() => {
    if (inMock) return;
    return onLauncherCommand("main", (request) => {
      // Before the set-up ends there is nothing to open.
      if (screenNow.current === "setup") return;
      if (request.command === "open_settings") {
        openSettingsNow.current();
        return;
      }
      // An area opened from the launcher leaves the settings: ask first.
      leaveSettingsThenNow.current(() => {
        setAreaRequest({ key: request.area_key, at: Date.now() });
        setScreen("main");
      });
    });
  }, []);

  // The window of the settings is closed: what is not saved, and a recording
  // that runs, are asked about first.
  const unsaved = useRef(false);
  const [leaveRequest, setLeaveRequest] = useState(0);
  const askToLeave = () => {
    if (unsaved.current) setLeaveRequest((count) => count + 1);
    else goBack();
  };
  const askToLeaveNow = useRef(askToLeave);
  askToLeaveNow.current = askToLeave;
  useEffect(() => {
    if (!onlySettings) return;
    const stop = getCurrentWindow().onCloseRequested((event) => {
      // This page closes it, so that nothing is lost or left half done.
      event.preventDefault();
      if (screenNow.current !== "settings") closeWindow();
      else leaveSettingsThenNow.current(() => askToLeaveNow.current());
    });
    return () => void stop.then((stopListening) => stopListening());
  }, []);

  // Above every page, so that music goes on in Settings too.
  const { playback, onCard } = useWindowPlayback(
    notificationHub.bridge,
    onlySettings ? "settings" : "main",
  );
  const musicPlayer = useMusicPlayer(playback);
  // The small playing row was touched: back to the player's card in Chat.
  const openPlayer = (playerId: string) => {
    leaveSettingsThen(() => {
      playback.showCard(playerId);
      setAreaRequest({ key: "chat", at: Date.now() });
      setScreen("main");
    });
  };

  // A call goes on in Settings too: its folded row has a place there.
  const [callLive, setCallLive] = useState(false);
  const [callPlace, setCallPlace] = useState<HTMLElement | null>(null);

  // The phone: open the screen the person chose, once, when it is read. A
  // `?area=` at start wins.
  const {
    openingScreen,
    loaded: openingLoaded,
    followSaved,
  } = useOpeningScreen(notificationHub.bridge);
  // Settings saves "Opens on" itself; the back target follows what was saved.
  const followRef = useRef(followSaved);
  followRef.current = followSaved;
  const watchedStore = useMemo<SettingsStore>(
    () => ({
      ...settingsStore,
      save: async (changes) => {
        const outcome = await settingsStore.save(changes);
        const applied = outcome.applied.find(
          (change) => change.setting_key === "opening_screen",
        );
        if (applied) followRef.current(applied.value);
        return outcome;
      },
    }),
    [],
  );
  const openedAtStart = useRef(false);
  useEffect(() => {
    if (!phone || !openingLoaded || openedAtStart.current) return;
    openedAtStart.current = true;
    if (areaAtStart === undefined) {
      setAreaRequest({ key: openingScreen, at: Date.now() });
    }
  }, [openingLoaded, openingScreen]);

  // The phone's back button: close the sheet, leave Settings, go to the
  // opening screen, then the system leaves the app.
  const [sheetOpen, setSheetOpen] = useState(false);
  const areaSheetOpen = useSheetIsOpen();
  const [openKey, setOpenKey] = useState(areaAtStart ?? "overview");
  const step = backStep({
    sheetOpen,
    cardListOpen,
    areaSheetOpen,
    inSettings: screen === "settings",
    openKey,
    openingScreen,
    inSetup: screen === "setup",
  });
  useBackButton(phone ? step : "leave-app", (next) => {
    if (next === "close-sheet") setSheetOpen(false);
    else if (next === "to-opening-screen")
      setAreaRequest({ key: openingScreen, at: Date.now() });
    // Escape goes to the document and bubbles: an open card list, sheet or
    // leave question closes on it, else Settings clears a search, asks about unsaved
    // changes, and only then leaves.
    else pressEscape();
  });

  // The All sheet has a tile, and the side bar an entry, that opens the admin
  // panel signed in, for a person (a household device has none, and gets no
  // link). A member has a page of their own there.
  const {
    personId,
    household,
    signedIn,
    identityKnown,
    unauthenticated,
    assistants,
  } = useSession(notificationHub.bridge);
  const version = useHeemVersions(notificationHub.bridge);
  const voiceRecorded = useVoiceRecorded(notificationHub.bridge);
  // At the foot of the settings' side bar.
  const people = usePeople(notificationHub.bridge, personId ?? "");
  const me = people.find((entry) => entry.personId === personId);
  const householdDevices = useHouseholdDevices(
    notificationHub.bridge,
    personId,
    signedIn,
    screen === "settings",
  );
  // This device's own id, for "Dangerous actions" in the settings.
  const [ownDeviceId, setOwnDeviceId] = useState<string>();
  useEffect(() => {
    void deviceOwner.then((owner) => setOwnDeviceId(owner.device));
  }, []);
  // What "Reset this app" and "Sign out" need, in every kind of settings.
  const dangerous = {
    runner: resetRunner,
    deviceId: ownDeviceId,
    signedIn,
  };
  // The kiosk is asked for only once the server or the stored identity says
  // that this is a household device.
  const form = deviceForm();
  const awaitingIdentity =
    screen !== "setup" && form !== "desktop" && !identityKnown;
  // Every household device does all that a household tablet does (decision
  // 2182).
  const kiosk =
    screen !== "setup" &&
    identityKnown &&
    !unauthenticated &&
    household === true;
  // A desktop that lets no app place a window, such as GNOME on Wayland, has
  // every card in this page: also a ringing timer and a sent clipboard item.
  const ownCards = !cardsApart && !phone && !inMock && !kiosk;
  const timersInSight = useTimersInSight(
    screen === "main" && openKey === "timers",
  );
  useTalkWhileMuted(showCard, dismissCard, ownCards);
  const microphoneMute = useMicrophoneMute(
    phone || kiosk ? undefined : listeningApi,
  );
  const listeningNow = useListeningNow(phone ? undefined : listeningApi);
  const surroundings = useCardSurroundings();
  const cardDetail = ownCards ? surroundings.detail : "everything";
  const cardsWait = cardDetail === "nothing";
  // Only a change of it: opening the card list holds the cards too.
  const cardsWaited = useRef(false);
  useEffect(() => {
    if (cardsWait === cardsWaited.current) return;
    cardsWaited.current = cardsWait;
    holdCards(cardsWait);
  }, [cardsWait, holdCards]);
  const ringing = useRingingTimers(
    notificationHub.bridge,
    ownCards,
    cardDetail,
  );
  useSentItems(notificationHub.bridge, showCard, playSentItemSound, ownCards);
  useSignInEnded(notificationHub.bridge, clearCards);
  // Nor do the words somebody typed stay for who comes after them.
  useSignInEnded(notificationHub.bridge, dropSheets);
  // The household tablet keeps a person's accent for a conversation only
  // (TabletRoot), so the page's root leaves it out there.
  const { householdAccent, accentWhenFollowing } = useShownAccent(
    bridge,
    deviceOwner,
    kiosk,
  );
  const [adminBusy, setAdminBusy] = useState(false);
  const [adminError, setAdminError] = useState<string>();
  const openPanel = useCallback((page?: string) => {
    setAdminBusy(true);
    setAdminError(undefined);
    void openAdminPanel(notificationHub.bridge, openBrowser, page).then(
      (result) => {
        setAdminBusy(false);
        if (!result.ok) setAdminError(result.error);
      },
    );
  }, []);
  const adminLink: AllAreasLink = {
    key: "admin-panel",
    label: "Admin panel",
    icon: Monitor,
    busy: adminBusy,
    error: adminError,
    onPress: () => openPanel(),
  };
  // On a phone a report is reviewed in the admin panel: a touch on its
  // notification opens the browser there, once the server can sign it in.
  const [tapped, setTapped] = useState<{
    notificationId: string;
    at: number;
  }>();
  useEffect(() => {
    if (!phone) return;
    return watchTappedNotification((notificationId) =>
      setTapped({ notificationId, at: Date.now() }),
    );
  }, []);
  useEffect(() => {
    if (!tapped || !signedIn) return;
    setTapped(undefined);
    // Not a browser out of nowhere, when home is only reached much later.
    const isLate = () => Date.now() - tapped.at > REPORT_WAIT_MS;
    if (isLate()) return;
    reportOfNotification(notificationHub.bridge, tapped.notificationId).then(
      (reportKey) => {
        if (reportKey && !isLate()) openPanel(`feedback/${reportKey}`);
      },
      // The connection was lost: Heem is open, and its list has the row.
      () => {},
    );
  }, [tapped, signedIn, openPanel]);

  // Only the set-up is left for the main screens; a visit to Settings stays.
  const [onlyVoiceStep, setOnlyVoiceStep] = useState(false);
  // The page is about to load anew: what the set-up still finishes is nobody's.
  const startsAgain = useRef(false);
  useEffect(
    () =>
      followSession(bridge, {
        inSetup: () => screenNow.current === "setup",
        toVoiceStep: () => setOnlyVoiceStep(true),
        toMain: () => {
          if (screenNow.current === "setup") openMainNow.current();
        },
        // The page holds what it showed of the last person in many places, so
        // it loads anew. The mock's welcome never names a device.
        startAgain: () => {
          if (inMock) return;
          startsAgain.current = true;
          location.replace(location.pathname);
        },
      }),
    [],
  );

  // The main screens are where a restart returns to: tell the core, which
  // keeps it with the sign-in and forgets it with the sign-in.
  useEffect(() => {
    if (screen === "main")
      bridge.send("session.page_location", { location: "main" });
  }, [screen]);

  // Ctrl+, opens Settings (Settings handles its own Escape).
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.key === ",") {
        event.preventDefault();
        openSettings();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const slot = (name: Screen) => (screen === name ? "contents" : "hidden");

  return (
    <>
      {reached.has("setup") && (
        <div className={slot("setup")}>
          <SetupScreen
            bridge={bridge}
            walk={walk}
            commandKeysApi={commandKeysApi}
            onlyVoiceStep={onlyVoiceStep}
            signedIn={signedIn}
            openPage={openBrowser}
            onVoiceStepDone={() => {
              if (startsAgain.current) return;
              bridge.send("session.page_location", {
                location: voiceStepDoneLocation,
              });
            }}
            onFinished={() => {
              if (!startsAgain.current) openMain();
            }}
          />
        </div>
      )}
      {reached.has("main") && (
        <div className={slot("main")}>
          {awaitingIdentity ? null : kiosk ? (
            <TabletRoot
              bridge={notificationHub.bridge}
              listeningNow={listeningNow}
              playback={playback}
              onCard={onCard}
              reset={dangerous}
              accent={{
                store: settingsStore,
                householdAccent,
                accentWhenFollowing,
              }}
            />
          ) : (
            <DesktopScreens
              bridge={notificationHub.bridge}
              startArea={areaAtStart}
              onOpenSettings={openSettings}
              enrolmentApp={phone ? "phone" : "desktop"}
              microphoneMute={microphoneMute}
              assistantWindow={assistantWindow}
              playback={playback}
              onCard={onCard}
              onOpenPlayer={openPlayer}
              covered={screen !== "main"}
              coveredCallPlace={callPlace}
              onLiveChange={setCallLive}
              onUncover={() => leaveSettingsThen(() => setScreen("main"))}
              onOpenYourVoice={() => {
                setYourVoiceRequest((count) => count + 1);
                openSettings();
              }}
              areaRequest={areaRequest}
              sheetOpen={phone ? sheetOpen : undefined}
              onSheetOpenChange={phone ? setSheetOpen : undefined}
              onOpenKeyChange={setOpenKey}
              links={personId !== undefined ? [adminLink] : undefined}
              onAddGithubToken={addGithubToken}
              onOpenPanelPage={openPanelPage}
              onOpenReport={
                phone
                  ? (reportKey) => openPanel(`feedback/${reportKey}`)
                  : undefined
              }
            />
          )}
        </div>
      )}
      {reached.has("settings") && (
        <div className={slot("settings")}>
          <SettingsView
            store={phone ? watchedStore : settingsStore}
            version={version}
            householdDevices={householdDevices}
            assistants={assistants}
            leaveGate={leaveGate}
            commandKeysApi={commandKeysApi}
            assistantWindowApi={assistantWindowApi}
            listeningApi={listeningApi}
            microphoneApi={microphoneApi}
            cardTextApi={kiosk ? undefined : cardTextApi}
            // The household tablet's accent is in its own settings (TabletRoot).
            accent={
              kiosk
                ? undefined
                : {
                    device: !phone
                      ? "desktop"
                      : form === "tablet"
                        ? "tablet"
                        : "phone",
                    householdAccent,
                    accentWhenFollowing,
                  }
            }
            initialListeningDraft={listeningPreview?.draft}
            initialGroupId={settingsGroupAtStart}
            active={screen === "settings" && !cardListOpen}
            onLeave={goBack}
            ownWindow={
              phone || kiosk
                ? undefined
                : {
                    person: sidePersonOf(me),
                    onBack: onlySettings
                      ? undefined
                      : () => leaveSettingsThen(askToLeave),
                  }
            }
            leaveRequest={leaveRequest}
            onUnsavedChanges={(next) => {
              unsaved.current = next;
            }}
            playingRow={
              musicPlayer || callLive ? (
                <div className="flex flex-col gap-2">
                  {musicPlayer ? (
                    <PlayingRow
                      playback={playback}
                      player={musicPlayer}
                      onOpen={openPlayer}
                    />
                  ) : null}
                  {callLive ? <div ref={setCallPlace} /> : null}
                </div>
              ) : undefined
            }
            hideListening={phone}
            phoneSettingsApi={phoneSettingsApi}
            openYourVoiceRequest={yourVoiceRequest}
            voiceRecorded={voiceRecorded}
            yourVoice={{
              bridge: notificationHub.bridge,
              recorder: enrolmentRecorder,
              app: phone ? "phone" : "desktop",
              connected: signedIn,
              onOpenSystemSettings: phone ? openAppSettings : undefined,
            }}
            dangerous={{
              ...dangerous,
              // A household device has no person to sign out.
              actions:
                personId === undefined ? ["reset"] : ["reset", "sign_out"],
            }}
            hideDesktopOnly={phone}
            showOpeningScreen={phone}
            showVibration={phone && deviceForm() === "phone"}
            // A household device has no person it could be about.
            onOpenAboutYou={personId === undefined ? undefined : openAboutYou}
            // The household tablet files no reports from its settings.
            feedback={
              kiosk
                ? undefined
                : {
                    bridge: notificationHub.bridge,
                    deviceForm: !phone
                      ? "desktop"
                      : form === "tablet"
                        ? "tablet"
                        : "phone",
                    open: screen === "settings",
                  }
            }
          />
        </div>
      )}
      <NotificationCards
        cards={cards}
        detail={cardDetail}
        ringing={timersInSight ? undefined : ringing}
        listOpen={cardListOpen}
        held={cardsHeld}
        onListOpenChange={(open) => {
          // Opening the list hides the settings page and stops a recording:
          // ask first.
          if (open) openCardList({ setListOpen, holdCards }, leaveSettingsThen);
          else setListOpen(false);
        }}
      />
    </>
  );
}

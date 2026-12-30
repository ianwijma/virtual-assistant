import { Monitor } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  createResetRunner,
  useHeemVersions,
  watchQuietState,
} from "@heem/screens";
import {
  type AllAreasLink,
  dropSheets,
  LeaveSheetLayer,
  leaveSheets,
  PlayingRow,
  sheetsHoldInput,
  useMusicPlayer,
  useSheetIsOpen,
} from "@heem/ui";
import {
  type ReactNode,
  type Ref,
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from "react";
import { useShownAccent } from "./accent/useShownAccent";
import { watchAssignedAssistant } from "./chat/conversation";
import { enrolmentAppOf } from "./enrolment/enrolmentApp";
import { useVoiceRecorded } from "./enrolment/useVoiceRecorded";
import { createNotificationHub } from "./notificationHub";
import {
  hasDeliverySound,
  NotificationCards,
  type NotificationFeed,
  openCardList,
  useCardSurroundings,
  useNotificationCards,
  useRingingTimers,
  useSentItems,
  useSignInEnded,
  useTalkWhileMuted,
  useTimersInSight,
} from "./notifications";
import {
  addressOf,
  pageAt,
  stepsOutOfSettings,
  stepsToGroupList,
} from "./pageAddress";
import {
  backStep,
  openAdminPanel,
  pressEscape,
  reportOfNotification,
  useBackButton,
  useOpeningScreen,
} from "./phone";
import { usePlatform } from "./platform/PlatformProvider";
import type { AppPlatform } from "./platform/platform";
import { DesktopScreens, type DesktopScreensProps } from "./screens";
import type { OpenRequest } from "./screens/DesktopScreens";
import { watchVoiceState } from "./screens/lastVoiceState";
import { sidePersonOf } from "./screens/sidePerson";
import { usePeople } from "./screens/usePeople";
import { useSession, watchSession } from "./screens/useSession";
import {
  bridgeSettingsStore,
  type ListeningDraft,
  personOfDevice,
  type SettingsLeaveGate,
  type SettingsStore,
  SettingsView,
  useHouseholdDevices,
  useListeningNow,
  useMicrophoneMute,
} from "./settings";
import { closedWindow } from "./settings/closedWindow";
import { deviceForm } from "./setup/device-form";
import { followSession, voiceStepDoneLocation } from "./setup/followSession";
import { SetupScreen } from "./setup/SetupScreen";
import { watchGlanceBars } from "./tablet/lastGlanceBars";
import { TabletRoot } from "./tablet/TabletRoot";

type Screen = "setup" | "main" | "settings";

// How long a touch on a notification waits: for the server's word on a report,
// and in a web app for its row.
const REPORT_WAIT_MS = 60_000;
// `?settings=voice/listening` opens the Voice group.
const settingsGroupAtStart = new URLSearchParams(location.search)
  .get("settings")
  ?.split("/")[0];
// `?area=` opens that area of the shared screens at start (a main window the
// launcher made again).
const areaAtStart =
  new URLSearchParams(location.search).get("area") ?? undefined;

const voiceAddress = addressOf({ screen: "settings", groupId: "voice" });

/**
 * What the frame keeps for the whole run of the page. Call it once, right after
 * the bridge is opened and before the first render: it listens from then on.
 */
export function startAppFrame(bridge: Bridge, platform: AppPlatform) {
  // The server names the assistants right after the grant, before the main
  // screens exist, so listen from the start.
  watchAssignedAssistant(bridge);
  // One subscription to the notification messages feeds the card shelf and the
  // Overview list, so a notification sent before the screens mount reaches both.
  const notificationHub = createNotificationHub(bridge, {
    appSendsReceipts: platform.appSendsReceipts,
  });
  // A main window made again gets the latest session state at once, before the
  // screens mount: the session facts listen from the start too. The screens get
  // the hub's bridge, so the store is watched on that same one.
  const session = watchSession(notificationHub.bridge);
  watchVoiceState(notificationHub.bridge);
  watchQuietState(notificationHub.bridge);
  watchGlanceBars(notificationHub.bridge);
  /** Opens the admin panel, or a page of it, and gives why that failed. */
  const openPanelPage = async (page?: string, mayOpen?: () => boolean) => {
    // Nobody would answer: a browser would show an empty tab until then.
    if (!session.facts.signedIn) return "Home cannot be reached.";
    const result = await openAdminPanel(
      notificationHub.bridge,
      platform.openPage,
      page,
      mayOpen,
    );
    return result.ok ? undefined : result.error;
  };
  // One for the whole run, so leaving the settings loses nothing of a reset or a
  // sign out.
  const resetRunner = createResetRunner({
    bridge: notificationHub.bridge,
    begin: platform.reset.begin,
    restart: platform.reset.restart,
  });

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

  return {
    bridge,
    notificationHub,
    openPanelPage,
    // The admin adds a GitHub token on the admin panel's page "Feedback".
    addGithubToken: () => openPanelPage("feedback"),
    // What the assistants know about a person is on a page of the admin panel.
    openAboutYou: () => openPanelPage("about-you"),
    resetRunner,
    deviceOwner,
    // The store of this device's settings: it reads and saves once the id is
    // known.
    settingsStore: bridgeSettingsStore(bridge, deviceOwner, personOwner),
    /**
     * Closes this window. A sign-out or a reset runs in its page: while it works
     * the window stays, for some seconds, and while it waits for home or for a
     * restart the window only goes out of sight. Closed for good, it would stay
     * half done.
     */
    closeWindow: closedWindow(resetRunner, {
      close: (isBusy) => platform.mainWindow?.close(isBusy),
      show: () => platform.mainWindow?.showAgain(),
    }).close,
  };
}

/** `?view=settings` or `?view=main` opens that screen at start. */
function startScreen(onlySettings: boolean): Screen {
  const view = new URLSearchParams(location.search).get("view");
  // This window has no areas then.
  if (view === "main" && onlySettings) return "setup";
  return view === "settings" || view === "main" ? view : "setup";
}

/**
 * For the app around the frame, before it takes the whole page away. Not every
 * browser asks by itself then: Safari on an iPhone or iPad does not.
 */
export type PageLeave = {
  /** Something is typed or changed, and not saved or sent. */
  holdsInput: () => boolean;
  /** `go` runs at once, or once nothing is held any more. With Stay it does not. */
  askFirst: (go: () => void) => void;
};

export type AppFrameProps = Pick<
  DesktopScreensProps,
  | "assistantWindow"
  | "onReachHome"
  | "playback"
  | "onCard"
  | "callNotice"
  | "newerPageNotice"
  | "wakeWordNotice"
  | "readyNotice"
  | "listeningNow"
> & {
  /**
   * The app around the frame has the set-up itself, and knows whose device this
   * is: the frame shows the main screens from the start, also without home, and
   * never its own set-up. A household device never shows those of a person.
   */
  setUpAs?: "personal" | "household";
  /** See `HouseholdReset`. */
  isOtherVersion?: boolean;
  /** This page opens without home, which the settings then say. */
  opensWithoutHome?: boolean;
  /**
   * The device rings only after a touch. It stands in the place of
   * `wakeWordNotice`, which goes before it: one touch settles both.
   */
  ringNotice?: ReactNode;
  /** See `TabletRoot`. */
  idleNotice?: ReactNode;
  /** Filled for as long as the frame is there. */
  pageLeave?: Ref<PageLeave>;
  /** Goes through the set-up by itself. */
  walk?: boolean;
  /** What `startAppFrame` gave: the same object as long as the page lives. */
  wiring: ReturnType<typeof startAppFrame>;
  /** The feed of the cards this page draws. */
  feed: NotificationFeed;
  /** A listening draft to start with, for a preview. */
  initialListeningDraft?: ListeningDraft;
};

/** The set-up (five panes), then the shared screens. */
export function AppFrame({
  walk = false,
  setUpAs,
  isOtherVersion,
  opensWithoutHome,
  pageLeave,
  wiring,
  feed,
  onReachHome,
  playback,
  onCard,
  assistantWindow,
  callNotice,
  wakeWordNotice,
  ringNotice,
  idleNotice,
  newerPageNotice,
  readyNotice,
  // What the app around the frame knows of the sound of a call.
  listeningNow: soundOfCall,
  initialListeningDraft,
}: AppFrameProps) {
  const {
    bridge,
    notificationHub,
    openPanelPage,
    addGithubToken,
    openAboutYou,
    resetRunner,
    deviceOwner,
    settingsStore,
    closeWindow,
  } = wiring;
  const platform = usePlatform();
  const {
    isPhoneApp: phone,
    watchTappedNotification,
    mainWindow,
    launcher,
    systemNotifications,
  } = platform;
  const isSetUp = setUpAs !== undefined;
  // The pages of a household device have no address: none opens one.
  const addresses =
    setUpAs === "household" ? undefined : platform.pageAddresses;
  const form = platform.registrationForm();
  const isWebApp = form === "web_app";
  // The installed app on a computer.
  const isComputerApp = !phone && !isWebApp;
  // What this app is called in the settings and on a report.
  const shownForm = isWebApp
    ? "web_app"
    : isComputerApp
      ? "desktop"
      : form === "tablet"
        ? "tablet"
        : "phone";
  // The person chooses the screen that it opens on.
  const hasOpeningScreen = phone || isWebApp;
  // The launcher has the areas: this window is the set-up and the settings.
  const onlySettings = launcher?.hasAreas ?? false;
  // The page that the address asks for at start.
  const [pageAtStart] = useState(
    () => addresses && pageAt(addresses.read(), platform),
  );
  const [screen, setScreen] = useState<Screen>(() =>
    isSetUp ? (pageAtStart?.screen ?? "main") : startScreen(onlySettings),
  );
  // The desktop names the window after what it shows.
  useEffect(
    () => mainWindow?.tellShown(screen === "settings"),
    [screen, mainWindow],
  );
  // The screens to go back to, the last one on top. A window built straight
  // into the settings (by the launcher, for a paired person) goes back to the
  // main home, not to the set-up.
  const before = useRef<Screen[]>(screen === "settings" ? ["main"] : []);
  const goBack = () => {
    if (onlySettings) {
      closeWindow();
      return;
    }
    // The way back is that of the browser. Settings that were opened by their own
    // address have none: the screen behind them is then a page after them.
    const steps = addresses && stepsOutOfSettings(addresses.before());
    if (steps !== undefined) {
      addresses?.goBack(steps);
      return;
    }
    setScreen(before.current.pop() ?? (isSetUp ? "main" : "setup"));
  };

  const [areaRequest, setAreaRequest] = useState<{ key: string; at: number }>();
  const [openKey, setOpenKey] = useState(() =>
    pageAtStart?.screen === "main"
      ? pageAtStart.areaKey
      : (areaAtStart ?? "overview"),
  );
  // As the screens said it last, before this page is drawn again.
  const openKeyNow = useRef(openKey);
  const followOpenKey = useCallback((key: string) => {
    openKeyNow.current = key;
    setOpenKey(key);
  }, []);
  /** The screens opened another area by themselves, or a list in it. */
  const onOpenKeyChange = (key: string, inPlace = false) => {
    const isOther = key !== openKeyNow.current;
    if (addresses && isOther) {
      // The person chose a page before the one that it opens on was read.
      openedAtStart.current = true;
      setIsPageKnown(true);
      if (inPlace) takePlace();
    }
    followOpenKey(key);
  };
  const onOpenKeyChangeNow = useRef(onOpenKeyChange);
  onOpenKeyChangeNow.current = onOpenKeyChange;
  const [tellOpenKey] = useState(
    () => (key: string, inPlace?: boolean) =>
      onOpenKeyChangeNow.current(key, inPlace),
  );
  const openArea = useCallback(
    (key: string) => {
      setAreaRequest({ key, at: Date.now() });
      // The address never names the area before it on the way.
      if (addresses) followOpenKey(key);
    },
    [addresses, followOpenKey],
  );
  const [groupRequest, setGroupRequest] = useState<
    { groupId?: string } | undefined
  >(() => (pageAtStart?.screen === "settings" ? pageAtStart : undefined));
  const [shownGroupId, setShownGroupId] = useState(groupRequest?.groupId);
  const groupIdNow = useRef(shownGroupId);
  const followGroup = useCallback((groupId: string | undefined) => {
    groupIdNow.current = groupId;
    setShownGroupId(groupId);
  }, []);
  // The next address takes the place of the one that is there: nobody went
  // anywhere. The count makes sure that it is looked at.
  const isInPlace = useRef(true);
  const [settled, setSettled] = useState(0);
  const takePlace = useCallback(() => {
    isInPlace.current = true;
    setSettled((count) => count + 1);
  }, []);
  // A household device has none of the browser's notifications. Who it is, is
  // only known further down.
  const isKioskNow = useRef(false);
  const ownSystemNotifications = () =>
    isKioskNow.current ? undefined : systemNotifications;
  const {
    cards,
    showCard,
    dismiss: dismissCard,
    clearCards,
    listOpen: cardListOpen,
    setListOpen,
    holdCards,
    cardsHeld,
  } = useNotificationCards(
    feed,
    (delivered) => {
      // The desktop's own sound, for a delivery shown for the first time. The
      // phone plays its own in Kotlin.
      if (!phone) platform.cards?.playNotificationSound(delivered.arrival);
      // A browser makes the sound with its own notification, which a household
      // page has none of.
      ownSystemNotifications()?.show(delivered);
      if (isKioskNow.current && platform.playHouseholdNotificationSound) {
        void hasDeliverySound(bridge, delivered.arrival).then((hasSound) => {
          // Not for who is leaving: a reset or a sign-out runs.
          if (hasSound && !resetRunner.getSnapshot().working) {
            platform.playHouseholdNotificationSound?.();
          }
        });
      }
    },
    {
      changed: (notification) => ownSystemNotifications()?.update(notification),
      removed: (id) => ownSystemNotifications()?.takeDown(id),
    },
  );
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
    launcher?.openAfterSetUp();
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
  useEffect(() => {
    return launcher?.onCommand((request) => {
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
  }, [launcher]);

  // The window of the settings is closed: what is not saved, and a recording
  // that runs, are asked about first.
  const unsaved = useRef(false);
  const [leaveRequest, setLeaveRequest] = useState(0);
  // Where the person goes once they are let out. Left out: back.
  const afterLeave = useRef<() => void>(undefined);
  const askToLeave = (go?: () => void) => {
    afterLeave.current = go;
    if (unsaved.current) setLeaveRequest((count) => count + 1);
    else leave();
  };
  const leave = () => {
    const go = afterLeave.current ?? goBack;
    afterLeave.current = undefined;
    go();
  };
  const askToLeaveNow = useRef(askToLeave);
  askToLeaveNow.current = askToLeave;
  useEffect(() => {
    if (!onlySettings) return;
    // This page closes it, so that nothing is lost or left half done.
    return mainWindow?.onCloseRequested(() => {
      if (screenNow.current !== "settings") closeWindow();
      else leaveSettingsThenNow.current(() => askToLeaveNow.current());
    });
  }, [onlySettings, mainWindow, closeWindow]);

  const musicPlayer = useMusicPlayer(playback);
  // The small playing row was touched: back to the player's card in Chat.
  const openPlayer = (playerId: string) => {
    leaveSettingsThen(() => {
      playback.showCard(playerId);
      openArea("chat");
      setScreen("main");
    });
  };

  // A call goes on in Settings too: its folded row has a place there.
  const [callLive, setCallLive] = useState(false);
  const callLiveNow = useRef(callLive);
  callLiveNow.current = callLive;
  // Words in the bar of Chat go with the page.
  const dropChatWords = useRef<() => void>(undefined);
  const noteChatWords = useCallback((dropWords: (() => void) | undefined) => {
    dropChatWords.current = dropWords;
  }, []);
  // What goes on once somebody lets the words in Chat go.
  const [afterChatWords, setAfterChatWords] = useState<{ go: () => void }>();
  const holdsInput = () =>
    unsaved.current || sheetsHoldInput() || dropChatWords.current !== undefined;
  const holdsInputNow = useRef(holdsInput);
  holdsInputNow.current = holdsInput;
  useImperativeHandle(pageLeave, () => ({
    holdsInput: () => holdsInputNow.current(),
    askFirst: (go) => {
      const askAboutChat = () => {
        if (dropChatWords.current) setAfterChatWords({ go });
        else go();
      };
      leaveSettingsThenNow.current(() =>
        leaveSheets(() => {
          if (screenNow.current === "settings" && unsaved.current) {
            askToLeaveNow.current(askAboutChat);
          } else askAboutChat();
        }),
      );
    },
  }));
  const [callPlace, setCallPlace] = useState<HTMLElement | null>(null);

  // The phone and the web app: open the screen the person chose, once, when it is
  // read. A `?area=` at start wins, and so does an address.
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
    [settingsStore],
  );
  const openedAtStart = useRef(pageAtStart?.screen === "main");
  // Until then an address that names no page stays.
  const [isPageKnown, setIsPageKnown] = useState(pageAtStart !== undefined);
  useEffect(() => {
    if (!hasOpeningScreen || !openingLoaded || openedAtStart.current) return;
    openedAtStart.current = true;
    setIsPageKnown(true);
    // Behind the settings too, when the address asked for those.
    if (areaAtStart === undefined) openArea(openingScreen);
  }, [hasOpeningScreen, openingLoaded, openingScreen, openArea]);

  // The phone's back button: close the sheet, leave Settings, go to the
  // opening screen, then the system leaves the app.
  const [sheetOpen, setSheetOpen] = useState(false);
  const areaSheetOpen = useSheetIsOpen();
  const step = backStep({
    sheetOpen,
    cardListOpen,
    areaSheetOpen,
    inSettings: screen === "settings",
    openKey,
    openingScreen,
    inSetup: screen === "setup",
  });
  useBackButton(step, (next) => {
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
  }, [deviceOwner]);
  // What "Reset this app" and "Sign out" need, in every kind of settings.
  const dangerous = {
    runner: resetRunner,
    deviceId: ownDeviceId,
    signedIn,
  };
  // The kiosk is asked for only once the server or the stored identity says
  // that this is a household device, or the app around the frame does. That one
  // also holds once home removed the device, until the page begins again.
  // Every household device does all that a household tablet does (decision
  // 2182).
  const kiosk =
    setUpAs === "household" ||
    (screen !== "setup" &&
      identityKnown &&
      !unauthenticated &&
      household === true);
  const awaitingIdentity =
    !kiosk && screen !== "setup" && form !== "desktop" && !identityKnown;
  isKioskNow.current = kiosk;
  // The browser gets its service worker as soon as a person's page starts.
  useEffect(() => {
    if (!kiosk) return systemNotifications?.subscribe(() => {});
  }, [kiosk, systemNotifications]);
  // The browser's Back and Forward. What asks before it is left asks here too.
  const leaveForAddress = (address: string | undefined, go: () => void) => {
    // Something open on the page closes first, and the page stays.
    if (sheetOpen) {
      setSheetOpen(false);
      return;
    }
    if (cardListOpen || areaSheetOpen) {
      pressEscape();
      return;
    }
    const staysInSettings = pageAt(address, platform)?.screen === "settings";
    leaveSettingsThen(() =>
      leaveSheets(() => {
        if (screen === "settings" && !staysInSettings) askToLeave(go);
        else go();
      }),
    );
  };
  const goToAddress = (address: string | undefined) => {
    const page = pageAt(address, platform);
    // What still is open holds nothing that is not saved.
    dropSheets();
    setListOpen(false);
    takePlace();
    if (page?.screen === "settings") {
      setGroupRequest(page);
      followGroup(page.groupId);
    } else {
      openedAtStart.current = true;
      setIsPageKnown(true);
      openArea(page?.areaKey ?? openingScreen);
    }
    setScreen(page?.screen ?? "main");
  };
  const addressNow = useRef({ leaveForAddress, goToAddress });
  addressNow.current = { leaveForAddress, goToAddress };
  useEffect(
    () =>
      addresses?.onChange({
        holdsInput: () => holdsInputNow.current(),
        leave: (address, go) => addressNow.current.leaveForAddress(address, go),
        goTo: (address) => addressNow.current.goToAddress(address),
      }),
    [addresses],
  );
  // A household page in a browser has no address, and asks here before typed
  // words are lost.
  const asksBeforeUnload = isWebApp && setUpAs === "household";
  useEffect(() => {
    if (!asksBeforeUnload) return;
    const ask = (event: BeforeUnloadEvent) => {
      if (holdsInputNow.current()) event.preventDefault();
    };
    window.addEventListener("beforeunload", ask);
    return () => window.removeEventListener("beforeunload", ask);
  }, [asksBeforeUnload]);
  const hasAddress = isPageKnown && screen !== "setup" && !kiosk;
  useEffect(() => {
    if (!addresses || !hasAddress) return;
    addresses.show(
      addressOf(
        screen === "settings"
          ? { screen, groupId: groupIdNow.current }
          : { screen: "main", areaKey: openKeyNow.current },
      ),
      isInPlace.current,
    );
    isInPlace.current = false;
  }, [addresses, hasAddress, screen, openKey, shownGroupId, settled]);
  const closesOnBack = sheetOpen || cardListOpen || areaSheetOpen;
  useEffect(() => {
    if (hasAddress && closesOnBack) addresses?.hold();
  }, [addresses, hasAddress, closesOnBack]);
  // A desktop that lets no app place a window, such as GNOME on Wayland, has
  // every card in this page: also a ringing timer and a sent clipboard item.
  const ownCards =
    platform.cards !== undefined && !platform.cards.apart && !phone && !kiosk;
  const timersInSight = useTimersInSight(
    screen === "main" && openKey === "timers",
  );
  useTalkWhileMuted(showCard, dismissCard, ownCards);
  const microphoneMute = useMicrophoneMute(
    phone || kiosk ? undefined : platform.listening,
  );
  const listeningNow = useListeningNow(phone ? undefined : platform.listening);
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
  useSentItems(
    notificationHub.bridge,
    showCard,
    () => platform.cards?.playSentItemSound(),
    ownCards,
  );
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
  const openPanel = useCallback(
    (page?: string, mayOpen?: () => boolean) => {
      setAdminBusy(true);
      setAdminError(undefined);
      void openPanelPage(page, mayOpen).then((problem) => {
        setAdminBusy(false);
        setAdminError(problem);
      });
    },
    [openPanelPage],
  );
  const adminLink: AllAreasLink = {
    key: "admin-panel",
    label: "Admin panel",
    icon: Monitor,
    busy: adminBusy,
    error: adminError,
    onPress: () => openPanel(),
  };
  // In a web app a touch on the browser's notification opens what a touch on its
  // row opens: the Overview, and there what the row does.
  const [openRequest, setOpenRequest] = useState<OpenRequest>();
  const openTappedRow = (notificationId: string, until: number) => {
    const open = () => {
      // The screen that the person chose to open on does not take over.
      openedAtStart.current = true;
      setIsPageKnown(true);
      openArea("overview");
      setScreen("main");
      setOpenRequest({ notificationId, until });
      // Only now: a report may open in this very tab, over words not saved.
      setTapped({ notificationId, at: Date.now() });
    };
    setListOpen(false);
    setSheetOpen(false);
    leaveSettingsThen(() =>
      leaveSheets(() => {
        if (screenNow.current === "settings") askToLeave(open);
        else open();
      }),
    );
  };
  const openTappedRowNow = useRef(openTappedRow);
  openTappedRowNow.current = openTappedRow;
  // On a phone and in a web app a report is reviewed in the admin panel. A touch
  // on its notification opens the browser there, once the server can sign it in.
  const [tapped, setTapped] = useState<{
    notificationId: string;
    at: number;
  }>();
  useEffect(
    () =>
      watchTappedNotification?.((notificationId) => {
        const at = Date.now();
        if (isWebApp)
          openTappedRowNow.current(notificationId, at + REPORT_WAIT_MS);
        else setTapped({ notificationId, at });
      }),
    [watchTappedNotification, isWebApp],
  );
  // In a web app the person may have gone elsewhere since. And a browser opens no
  // new tab here, so the panel would take the place of Heem: then a call or words
  // in Chat keep it, and the person touches the row.
  const mayOpenReport = useCallback(
    () =>
      !isWebApp ||
      (screenNow.current === "main" &&
        openKeyNow.current === "overview" &&
        !callLiveNow.current &&
        !dropChatWords.current),
    [isWebApp],
  );
  // Read again at each change of these.
  const isOnOverview = screen === "main" && openKey === "overview";
  useEffect(() => {
    if (!tapped) return;
    if (isWebApp && !isOnOverview) return setTapped(undefined);
    if (!signedIn) return;
    setTapped(undefined);
    // Not a browser out of nowhere, when home is only reached much later.
    const isLate = () => Date.now() - tapped.at > REPORT_WAIT_MS;
    if (isLate()) return;
    reportOfNotification(notificationHub.bridge, tapped.notificationId).then(
      (reportKey) => {
        if (reportKey && !isLate() && mayOpenReport()) {
          // Once more when its address is there, which can take a while.
          openPanel(`feedback/${reportKey}`, mayOpenReport);
        }
      },
      // The connection was lost: Heem is open, and its list has the row.
      () => {},
    );
  }, [
    tapped,
    signedIn,
    isWebApp,
    isOnOverview,
    mayOpenReport,
    openPanel,
    notificationHub,
  ]);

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
          if (!platform.loadAnew) return;
          startsAgain.current = true;
          platform.loadAnew();
        },
      }),
    [bridge, platform],
  );

  // The main screens are where a restart returns to: tell the core, which
  // keeps it with the sign-in and forgets it with the sign-in.
  useEffect(() => {
    if (screen === "main")
      bridge.send("session.page_location", { location: "main" });
  }, [screen, bridge]);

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
            onlyVoiceStep={onlyVoiceStep}
            signedIn={signedIn}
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
              soundOfCall={soundOfCall}
              callNotice={callNotice}
              wakeWordNotice={wakeWordNotice ?? ringNotice}
              idleNotice={idleNotice}
              newerPageNotice={newerPageNotice}
              readyNotice={readyNotice}
              opensWithoutHome={opensWithoutHome}
              onReachHome={onReachHome}
              onHoldsWordsChange={noteChatWords}
              isAskingToLeave={afterChatWords !== undefined}
              playback={playback}
              onCard={onCard}
              reset={{ ...dangerous, isOtherVersion }}
              accent={{
                store: settingsStore,
                householdAccent,
                accentWhenFollowing,
              }}
            />
          ) : (
            <DesktopScreens
              bridge={notificationHub.bridge}
              startArea={addresses ? openKey : areaAtStart}
              onOpenSettings={openSettings}
              enrolmentApp={enrolmentAppOf(platform)}
              microphoneMute={microphoneMute}
              assistantWindow={assistantWindow}
              onReachHome={onReachHome}
              callNotice={callNotice}
              wakeWordNotice={wakeWordNotice ?? ringNotice}
              newerPageNotice={newerPageNotice}
              readyNotice={readyNotice}
              listeningNow={soundOfCall}
              playback={playback}
              onCard={onCard}
              onOpenPlayer={openPlayer}
              covered={screen !== "main"}
              coveredCallPlace={callPlace}
              onLiveChange={setCallLive}
              onHoldsWordsChange={noteChatWords}
              onUncover={() => leaveSettingsThen(() => setScreen("main"))}
              onOpenYourVoice={
                platform.enrolment &&
                (() => {
                  setYourVoiceRequest((count) => count + 1);
                  openSettings();
                })
              }
              areaRequest={areaRequest}
              openRequest={openRequest}
              // Known here where a Back closes it.
              sheetOpen={phone || addresses ? sheetOpen : undefined}
              onSheetOpenChange={phone || addresses ? setSheetOpen : undefined}
              onOpenKeyChange={tellOpenKey}
              links={personId !== undefined ? [adminLink] : undefined}
              onAddGithubToken={addGithubToken}
              onOpenPanelPage={openPanelPage}
              onOpenReport={
                isComputerApp
                  ? undefined
                  : (reportKey) => openPanel(`feedback/${reportKey}`)
              }
            />
          )}
        </div>
      )}
      {reached.has("settings") && (
        <div className={slot("settings")}>
          <SettingsView
            store={hasOpeningScreen ? watchedStore : settingsStore}
            version={{ ...version, opensWithoutHome }}
            householdDevices={householdDevices}
            assistants={assistants}
            leaveGate={leaveGate}
            commandKeysApi={platform.commandKeys}
            assistantWindowApi={platform.assistantWindowSettings}
            listeningApi={platform.listening}
            microphoneApi={platform.microphone}
            cardTextApi={kiosk ? undefined : platform.cardText}
            systemNotificationsApi={kiosk ? undefined : systemNotifications}
            appUpdateApi={kiosk ? undefined : platform.appUpdate}
            // The household tablet's accent is in its own settings (TabletRoot).
            accent={
              kiosk
                ? undefined
                : {
                    // A web app is drawn as the device that its browser is on.
                    device: shownForm === "web_app" ? deviceForm() : shownForm,
                    previewTitle: isWebApp ? "This web app" : undefined,
                    householdAccent,
                    accentWhenFollowing,
                  }
            }
            initialListeningDraft={initialListeningDraft}
            initialGroupId={groupRequest?.groupId ?? settingsGroupAtStart}
            groupRequest={groupRequest}
            onGroupShown={(groupId, byItself) => {
              if (byItself && screen === "settings") takePlace();
              followGroup(groupId);
            }}
            goBackToList={() => {
              const steps = addresses && stepsToGroupList(addresses.before());
              if (steps === undefined) return false;
              addresses?.goBack(steps);
              return true;
            }}
            active={screen === "settings" && !cardListOpen}
            onLeave={leave}
            onStay={() => {
              afterLeave.current = undefined;
            }}
            ownWindow={
              phone || kiosk
                ? undefined
                : {
                    person: sidePersonOf(me),
                    onBack: onlySettings
                      ? undefined
                      : () => leaveSettingsThen(() => askToLeave()),
                    hasBackOnList: isWebApp,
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
            hideListening={phone || !platform.listening}
            phoneSettingsApi={platform.phoneSettings}
            webAppListening={
              platform.webAppListening && {
                api: platform.webAppListening,
                bridge: notificationHub.bridge,
                notice: wakeWordNotice,
              }
            }
            goBackToVoice={() => {
              if (addresses?.before()[0] !== voiceAddress) return false;
              addresses.goBack(1);
              return true;
            }}
            openYourVoiceRequest={yourVoiceRequest}
            voiceRecorded={voiceRecorded}
            yourVoice={
              platform.enrolment && {
                bridge: notificationHub.bridge,
                recorder: platform.enrolment.recorder,
                app: enrolmentAppOf(platform),
                connected: signedIn,
                onOpenSystemSettings: platform.openAppSettings,
                onShowCertificate: platform.openCertificatePage,
              }
            }
            dangerous={{
              ...dangerous,
              // A web app has words of its own for what did not work.
              form: isWebApp ? form : undefined,
              // A household device has no person to sign out.
              actions:
                personId === undefined ? ["reset"] : ["reset", "sign_out"],
            }}
            hideDesktopOnly={!isComputerApp}
            // A browser plays none of these sounds.
            hideSounds={!platform.canTalk || isWebApp}
            showOpeningScreen={hasOpeningScreen}
            showVibration={phone && deviceForm() === "phone"}
            // A household device has no person it could be about.
            onOpenAboutYou={personId === undefined ? undefined : openAboutYou}
            // The household tablet files no reports from its settings.
            feedback={
              kiosk
                ? undefined
                : {
                    bridge: notificationHub.bridge,
                    deviceForm: shownForm,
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
      {/* Words in Chat cannot be saved: they stay, or they go. */}
      <LeaveSheetLayer
        className="fixed!"
        open={afterChatWords !== undefined}
        withoutSaving={{
          title: "Load without sending?",
          sentence: "What you typed in Chat is not sent yet.",
          goLabel: "Load",
        }}
        onDiscard={() => {
          dropChatWords.current?.();
          setAfterChatWords(undefined);
          afterChatWords?.go();
        }}
        onStay={() => setAfterChatWords(undefined)}
      />
    </>
  );
}

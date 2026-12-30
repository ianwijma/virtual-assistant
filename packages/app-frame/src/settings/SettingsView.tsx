import { CaretRight, MagnifyingGlass } from "@heem/assets/icons";
import type { Bridge, DeviceForm, FeedbackKind } from "@heem/bridge";
import {
  DangerSettings,
  type DangerSettingsProps,
  dangerSearchTexts,
  type EnrolmentScreen,
  FeedbackSettings,
  feedbackRows,
  isReportInPage,
  useDrawnAsPhone,
} from "@heem/screens";
import {
  Backdrop,
  BackLink,
  Banner,
  BannerSlot,
  Button,
  type DeviceKind,
  type HeemVersions,
  Icon,
  LeaveSheetLayer,
  List,
  PageHead,
  Row,
  RowValue,
  SaveBar,
  SaveDock,
  Search,
  Segmented,
  Select,
  Setting,
  SettingsField,
  SettingsGroup,
  SideBar,
  type SideBarPerson,
  saveRoom,
  Toggle,
  TopBar,
  TopDock,
  TopRoom,
  VersionLine,
} from "@heem/ui";
import {
  lazy,
  type ReactNode,
  type Ref,
  Suspense,
  useCallback,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { FollowedAccent } from "../accent/useShownAccent";
import type { AssistantWindowApi } from "../assistantWindow/assistantWindowSettings";
import { useAssistantWindowDraft } from "../assistantWindow/useAssistantWindowSettings";
import {
  SystemNotificationsSetting,
  systemNotificationsWords,
  useSystemNotificationsState,
} from "../notifications/systemNotifications";
import type { SystemNotifications } from "../platform/platform";
import { AboutYouRow, aboutYouWords } from "./AboutYouRow";
import { AccentRow } from "./AccentRow";
import { AssistantWindowPage } from "./AssistantWindowPage";
import type { AppUpdateApi } from "./appUpdate";
import {
  CardTextSettings,
  cardTextSearchTexts,
  NewSignInBanner,
} from "./CardTextSettings";
import type { CardTextApi } from "./cardText";
import type { CommandKeysApi } from "./commandKeys";
import {
  AlarmsHiddenRow,
  DoNotDisturbSetting,
  doNotDisturbWords,
} from "./DoNotDisturbSetting";
import { DraftAccentPage } from "./DraftAccentPage";
import type { SettingsDraft } from "./draft";
import { HouseholdDevicesRows } from "./HouseholdDevicesRows";
import { ListeningPage, MutedBanner } from "./ListeningPage";
import { type ListeningApi, sharesAChord } from "./listening";
import type { ListeningDraft } from "./listeningDraft";
import { MicrophoneSetting } from "./MicrophoneSetting";
import { type MicrophoneApi, missingSound } from "./microphone";
import { PhoneListeningPage, usePhoneListening } from "./PhoneListeningPage";
import { type PhoneSettingsApi, phoneListeningValue } from "./phoneSettings";
import { SettingNotices } from "./SettingNotices";
import { ShortcutsPage } from "./ShortcutsPage";
import {
  assistantSettings,
  desktopOnlySettings,
  listeningPageId,
  type SettingDefinition,
  type SettingsStore,
  type SettingValue,
  sayMoreSetting,
  settingDefinitions,
  settingsGroups,
  withAssistants,
} from "./store";
import { UpdateRows, updateSearchTexts } from "./UpdateRows";
import { useAppUpdate } from "./useAppUpdate";
import { useCommandKeys } from "./useCommandKeys";
import type { KnownHouseholdDevices } from "./useHouseholdDevices";
import { useListening } from "./useListening";
import { useNarrowSettings } from "./useNarrowSettings";
import { useSettingsDraft } from "./useSettingsDraft";
import {
  useHearsInView,
  WebAppListeningPage,
  type WebAppListeningSetup,
} from "./WebAppListeningPage";
import {
  YourVoicePage,
  type YourVoiceSetup,
  yourVoiceValue,
} from "./YourVoicePage";

/**
 * The way out of the settings for the app around them (decision 1965).
 * `requestLeave(then, onDropped)` runs `then` at once, or, while the page
 * "Your voice" records, after "Stop" on the "Stop recording?" sheet. "Keep
 * recording", or a recording that ends another way, drops `then` and runs
 * `onDropped`. While one request waits, a new one is ignored: neither of its
 * callbacks runs. Returns true only when this request now waits.
 */
export type SettingsLeaveGate = {
  requestLeave: (then: () => void, onDropped?: () => void) => boolean;
};

export type SettingsViewProps = {
  store: SettingsStore;
  /** The assistants of this device. With several, a person chooses among them. */
  assistants?: { assistantId: string; name: string }[];
  /** Filled with the leave gate while the view is mounted. */
  leaveGate?: Ref<SettingsLeaveGate>;
  /** The desktop's microphone choice, shown in the Sound group. Without it no Microphone row. */
  microphoneApi?: MicrophoneApi;
  /**
   * What the cards of this computer show while the screen is shared. Without it
   * there is no group "Notifications" (the phone, a household computer).
   */
  cardTextApi?: CardTextApi;
  /**
   * The browser's own notifications, with a switch in the same group, which a
   * web app then has.
   */
  systemNotificationsApi?: SystemNotifications;
  /**
   * The desktop client's own update. Without it, or where the app does not
   * update itself, there is no group "Updates" and no bar.
   */
  appUpdateApi?: AppUpdateApi;
  /**
   * The accent of this device: its kind, the household's accent, and what the
   * device shows while it follows that. Without it no Accent row.
   * `previewTitle`: what its preview is called, where the kind does not say it.
   */
  accent?: FollowedAccent & {
    device: Exclude<DeviceKind, "admin">;
    previewTitle?: string;
  };
  /**
   * Told when the count of unsaved changes goes between none and some. The
   * shell's close event uses it to ask Save, Discard or Stay.
   */
  onUnsavedChanges?: (hasUnsavedChanges: boolean) => void;
  /**
   * The household's devices, for the switches of what they may say of this
   * person. None, or no person: there is no such group.
   */
  householdDevices?: KnownHouseholdDevices;
  /** A draft to start with, for a preview. */
  initialDraft?: SettingsDraft;
  /** When false, the view ignores keys (it is hidden, or the card list is open). */
  active?: boolean;
  /** Called when the person leaves Settings. */
  onLeave?: () => void;
  /**
   * A count that goes up when something else asks to leave (the X of the
   * window): with unsaved changes the view asks Save, Discard or Stay.
   */
  leaveRequest?: number;
  /**
   * The global keys of this desktop. Without it there is no group "Shortcuts"
   * (the phone).
   */
  commandKeysApi?: CommandKeysApi;
  /** The choices about the assistant's own window. Without it no such group. */
  assistantWindowApi?: AssistantWindowApi;
  /** The listening setting of this desktop. Without it, give `hideListening`. */
  listeningApi?: ListeningApi;
  /** A listening draft to start with, for a preview. */
  initialListeningDraft?: ListeningDraft;
  /** Called when the person was asked before leaving, and does not leave. */
  onStay?: () => void;
  /** The group to open at start, for a preview or an address. */
  initialGroupId?: string;
  /**
   * Show this group now, or without one what the settings open with: the list
   * where the window is narrow. A new object asks again.
   */
  groupRequest?: { groupId?: string };
  /**
   * Told which group shows, or none on the list and until one is chosen.
   * `byItself`: the person did not go there, such as when the window got wider.
   */
  onGroupShown?: (groupId: string | undefined, byItself: boolean) => void;
  /**
   * Goes back to the list as the browser does. False when it cannot, and the
   * list then shows without it.
   */
  goBackToList?: () => boolean;
  /**
   * Leave out the Listening page of the Voice group (the phone has no
   * listening commands); the listening api is then never called.
   */
  hideListening?: boolean;
  /**
   * What a phone or tablet keeps itself: a Listening page of its own in the
   * Voice group, and in Sound whether alarms ring through Do Not Disturb.
   */
  phoneSettingsApi?: PhoneSettingsApi;
  /**
   * The Listening page of a web app in the Voice group. It is told and asked for
   * as a group of its own, `listeningPageId`.
   */
  webAppListening?: WebAppListeningSetup;
  /** Goes back from that page to its group, as `goBackToList` does. */
  goBackToVoice?: () => boolean;
  /**
   * The page "Your voice" in the Voice group. Without it there is no such
   * page (a household computer).
   */
  yourVoice?: YourVoiceSetup;
  /** Whether the person's voice is recorded, for always listening. */
  voiceRecorded?: boolean;
  /**
   * A count that goes up when something else asks for the page "Your voice"
   * (the cards in the assistant's area): the view then shows that page.
   */
  openYourVoiceRequest?: number;
  /** Show the "Opens on" row. The desktop leaves it out. */
  showOpeningScreen?: boolean;
  /** Show the "Vibration" row. A phone only: not a tablet, not the desktop. */
  showVibration?: boolean;
  /** Leave out settings for a desktop only (the phone has no launcher). */
  hideDesktopOnly?: boolean;
  /** Leave out the settings of sounds, for a device that plays none. */
  hideSounds?: boolean;
  /** The small rows of what plays and of a call, under the page and in a place of their own. */
  playingRow?: ReactNode;
  /**
   * The group "Feedback", to report a bug or suggest a feature. Without it
   * there is no such group. `open` is false once the person left the settings.
   */
  feedback?: { bridge: Bridge; deviceForm: DeviceForm; open?: boolean };
  /**
   * Opens the page "About you" of the admin panel, and gives why that failed.
   * Without it there is no such group (a household device).
   */
  onOpenAboutYou?: () => Promise<string | undefined>;
  /**
   * What "Reset this app" and "Sign out" need. Without it there is no group
   * "Dangerous actions".
   */
  dangerous?: Omit<DangerSettingsProps, "shown">;
  /** The version, under the list of groups. */
  version?: HeemVersions;
  /**
   * The settings fill a window on a computer: the app's side bar with the
   * groups and the person, beside the page. `onBack`: the window has other
   * pages to go back to. `hasBackOnList`: the list of a narrow window has that
   * way back too, for a browser, which may have no Escape key.
   */
  ownWindow?: {
    person?: SideBarPerson;
    onBack?: () => void;
    hasBackOnList?: boolean;
  };
};

/**
 * The Save bar floats over the content with margins of its own; these keep
 * it off the system bars. They are 0 off the phone. (The root's own padding
 * does not move an absolutely placed child.)
 */
const saveDockClear =
  "mr-[var(--safe-right,0px)] mb-[var(--safe-bottom,0px)] ml-[var(--safe-left,0px)]";

/** What scrolls on a phone's page that lies over the whole window. */
const phonePageScroll =
  "min-h-[0] flex-1 overflow-y-auto pr-[calc(var(--s-3)+var(--safe-right,0px))] pb-[calc(var(--s-3)+var(--safe-bottom,0px))] pl-[calc(var(--s-3)+var(--safe-left,0px))]";

/**
 * The width of the groups column: the SideBar's (240 px roomy, 216 px
 * compact), set as the same local variable. The token theme clears Tailwind's
 * spacing scale, so a class such as `md:w-64` makes no style.
 */
const sideWidth =
  "[--side-w:calc(var(--s-16)*4-var(--s-4))] in-[.compact]:[--side-w:calc(var(--s-16)*3+var(--s-6))]";

/** Stands in for the listening commands where there are none (the phone). */
const inertListeningApi: ListeningApi = {
  read: () => Promise.reject(new Error("Listening is not on this device.")),
  setMuted: () => Promise.reject(new Error("Listening is not on this device.")),
  setAlways: () =>
    Promise.reject(new Error("Listening is not on this device.")),
  setKeys: () => Promise.reject(new Error("Listening is not on this device.")),
  onStatus: (_callback, onSubscribed) => {
    onSubscribed?.();
    return () => {};
  },
};

// The About page holds the long licence list: its code and data load when it
// opens. A web app gets them from home, which may be out of reach.
const AboutPage = lazy(() =>
  import("./AboutPage").catch(() => ({ default: AboutNotLoaded })),
);

function AboutNotLoaded(_: { className?: string }) {
  return (
    <Banner kind="error">
      This page could not be loaded. Open Heem again once home can be reached.
    </Banner>
  );
}

const noAssistants: { assistantId: string; name: string }[] = [];
const noDevices: KnownHouseholdDevices = { devices: [], notLoaded: false };

/** The group that a page is in: `voice` of `voice/listening`. */
const groupOf = (pageId: string | undefined) => pageId?.split("/")[0];

const matches = (text: string, search: string) =>
  text.toLowerCase().includes(search.trim().toLowerCase());

/**
 * The settings of this device: groups with a search, the group's settings,
 * and the Save bar. The third column (the chosen setting's page) is left out
 * for now. Below 768 wide it is the list of groups first, then the chosen
 * group's page with a way back.
 */
export function SettingsView({
  store,
  version,
  assistants = noAssistants,
  playingRow,
  leaveGate,
  onUnsavedChanges,
  initialDraft,
  active = true,
  onLeave,
  leaveRequest = 0,
  commandKeysApi,
  assistantWindowApi,
  listeningApi,
  initialListeningDraft,
  onStay,
  initialGroupId,
  groupRequest,
  onGroupShown,
  goBackToList,
  hideListening = false,
  phoneSettingsApi,
  webAppListening,
  goBackToVoice,
  showOpeningScreen = false,
  showVibration = false,
  hideDesktopOnly = false,
  hideSounds = false,
  microphoneApi,
  cardTextApi,
  systemNotificationsApi,
  appUpdateApi,
  accent,
  yourVoice,
  voiceRecorded,
  openYourVoiceRequest = 0,
  feedback,
  onOpenAboutYou,
  dangerous,
  householdDevices = noDevices,
  ownWindow,
}: SettingsViewProps) {
  const settings = useSettingsDraft(store, initialDraft, active);
  const listening = useListening(
    hideListening || !listeningApi ? inertListeningApi : listeningApi,
    initialListeningDraft,
  );
  const commandKeys = useCommandKeys(commandKeysApi);
  const phoneListening = usePhoneListening(phoneSettingsApi);
  const hearsInView = useHearsInView(webAppListening?.api);
  const hasWebAppListening = webAppListening !== undefined;
  const appUpdate = useAppUpdate(appUpdateApi);
  const systemNotificationsState = useSystemNotificationsState(
    systemNotificationsApi,
  );
  const assistantWindow = useAssistantWindowDraft(assistantWindowApi, active);
  const [search, setSearch] = useState("");
  const [asking, setAsking] = useState(false);
  const [leaveAfterSave, setLeaveAfterSave] = useState(false);
  const [askedGroupId, setChosenGroupId] = useState(groupOf(initialGroupId));
  // The page of the Voice group that shows. The desktop starts on Listening;
  // the phone starts on the list, and "Your voice" opens a page of its own.
  const [chosenVoicePage, setChosenVoicePage] = useState<
    "listening" | "your_voice" | undefined
  >(
    hasWebAppListening && initialGroupId === listeningPageId
      ? "listening"
      : undefined,
  );
  const voicePage =
    chosenVoicePage ?? (hideListening ? undefined : "listening");
  const chosenGroupId = askedGroupId ?? settingsGroups[0].group_id;
  const groupsNav = useRef<HTMLElement>(null);
  const backToList = useRef<HTMLDivElement>(null);
  // Where the focus was when the window crossed the width: a wide window has
  // no way back, and a narrow one with a page has no groups.
  const focusWas = useRef<"groups" | "back">(undefined);
  const { narrow, onList, showList, showPage } = useNarrowSettings(
    initialGroupId !== undefined,
    () => {
      const focused = document.activeElement;
      focusWas.current = groupsNav.current?.contains(focused)
        ? "groups"
        : backToList.current?.contains(focused)
          ? "back"
          : undefined;
    },
  );
  // The way back on a page takes the place of that page, when no list came
  // before it.
  const isBackToList = useRef(false);
  const isBackToVoice = useRef(false);
  const backToVoice = () => {
    if (goBackToVoice?.()) return;
    isBackToVoice.current = true;
    setChosenVoicePage(undefined);
  };
  const backToVoiceNow = useRef(backToVoice);
  backToVoiceNow.current = backToVoice;
  const goBackToListNow = useRef(goBackToList);
  goBackToListNow.current = goBackToList;
  const backToGroups = useCallback(() => {
    if (goBackToListNow.current?.()) return;
    isBackToList.current = true;
    showList();
  }, [showList]);
  const isAtListening =
    hasWebAppListening && askedGroupId === "voice" && voicePage === "listening";
  const shownGroupId = onList
    ? undefined
    : isAtListening
      ? listeningPageId
      : askedGroupId;
  const wasNarrow = useRef(narrow);
  const onGroupShownNow = useRef(onGroupShown);
  onGroupShownNow.current = onGroupShown;
  // `onList` too: also a page without a name of its own goes back to the list.
  useEffect(() => {
    const byItself =
      wasNarrow.current !== narrow ||
      (onList && isBackToList.current) ||
      isBackToVoice.current;
    wasNarrow.current = narrow;
    isBackToList.current = false;
    isBackToVoice.current = false;
    onGroupShownNow.current?.(shownGroupId, byItself);
  }, [shownGroupId, narrow, onList]);
  // The results of a search show under its field, in place of the list.
  const listOnly = onList && !search.trim();
  // It goes on to the other one. A focus that stays in view is left alone.
  useLayoutEffect(() => {
    const was = focusWas.current;
    focusWas.current = undefined;
    const nav = groupsNav.current;
    if (!narrow && was === "back")
      nav
        ?.querySelector<HTMLElement>("[data-chosen-group], [aria-current]")
        ?.focus();
    else if (narrow && was === "groups" && nav?.classList.contains("hidden"))
      backToList.current?.querySelector<HTMLElement>("button")?.focus();
  }, [narrow]);
  // Going between the list and a page takes the focus along: what it was on
  // is gone.
  const wasOnList = useRef(onList);
  useEffect(() => {
    if (wasOnList.current === onList) return;
    wasOnList.current = onList;
    if (!narrow) return;
    const next = onList
      ? // Someone who types in the search keeps the focus there.
        groupsNav.current?.contains(document.activeElement)
        ? null
        : groupsNav.current?.querySelector<HTMLElement>("[data-chosen-group]")
      : backToList.current?.querySelector<HTMLElement>("button");
    next?.focus();
  }, [onList, narrow]);
  const yourVoiceOnPhone = useDrawnAsPhone(yourVoice?.app);
  // A web app draws both pages of the group alike.
  const webAppListeningOnPhone = hasWebAppListening && yourVoiceOnPhone;
  const [yourVoiceKind, setYourVoiceKind] = useState<
    EnrolmentScreen["kind"] | undefined
  >();
  const voiceGroupShown =
    !hideListening || !!yourVoice || !!phoneSettingsApi || hasWebAppListening;
  const voiceShown =
    voiceGroupShown && !search.trim() && chosenGroupId === "voice";
  // The accent's page, in place of the Look group's settings.
  const [accentPageOpen, setAccentPageOpen] = useState(false);
  // Raised by Discard, so the accent's page starts again from what is saved.
  const [discards, setDiscards] = useState(0);
  const accentShown =
    !!accent && accentPageOpen && !search.trim() && chosenGroupId === "look";
  // The page of a report, in place of the Feedback group's rows.
  const [reportPage, setReportPage] = useState<FeedbackKind>();
  const openReportPage = useCallback(
    (page: FeedbackKind | undefined) => {
      if (page) {
        // Also from a search, which closes the page.
        setSearch("");
        setChosenGroupId("feedback");
        showPage();
      }
      setReportPage(page);
    },
    [showPage],
  );
  // A search finds the two rows on their title and description.
  const feedbackShown = !feedback
    ? []
    : feedbackRows
        .filter((row) =>
          search.trim()
            ? matches(row.title, search) || matches(row.description, search)
            : chosenGroupId === "feedback",
        )
        .map((row) => row.kind);

  // The cards ask for the page "Your voice": show the Voice group's page.
  // Starts at 0, so a request made before this view was mounted is honoured.
  const [seenYourVoiceRequest, setSeenYourVoiceRequest] = useState(0);
  useEffect(() => {
    if (openYourVoiceRequest === seenYourVoiceRequest) return;
    setSeenYourVoiceRequest(openYourVoiceRequest);
    setSearch("");
    setAccentPageOpen(false);
    setReportPage(undefined);
    setChosenGroupId("voice");
    setChosenVoicePage("your_voice");
    showPage();
  }, [openYourVoiceRequest, seenYourVoiceRequest, showPage]);

  const [seenGroupRequest, setSeenGroupRequest] = useState(groupRequest);
  useEffect(() => {
    if (!groupRequest || groupRequest === seenGroupRequest) return;
    setSeenGroupRequest(groupRequest);
    setSearch("");
    setAccentPageOpen(false);
    setReportPage(undefined);
    const { groupId } = groupRequest;
    if (hasWebAppListening) {
      setChosenVoicePage((page) =>
        groupId === listeningPageId
          ? "listening"
          : page === "listening"
            ? undefined
            : page,
      );
    }
    // The list keeps the group it came from, for the focus.
    if (groupId === undefined && narrow) return showList();
    setChosenGroupId(groupOf(groupId));
    showPage();
  }, [
    groupRequest,
    seenGroupRequest,
    hasWebAppListening,
    narrow,
    showList,
    showPage,
  ]);

  // Leaving the page "Your voice" while it records goes through the area's
  // "Stop recording?" sheet first: the area is told with `voiceLeaveRequest`
  // and calls `onVoiceLeaveAllowed` once Stop was chosen.
  const [voiceLeaveRequest, setVoiceLeaveRequest] = useState(0);
  const afterVoiceLeave = useRef<
    { then: () => void; onDropped?: () => void } | undefined
  >(undefined);
  const recordingNow =
    voicePage === "your_voice" && yourVoiceKind === "recording";
  const leaveYourVoice = useCallback(
    (then: () => void, onDropped?: () => void) => {
      if (!recordingNow) {
        then();
        return false;
      }
      // While a request waits, a new one is ignored: the first is kept.
      if (afterVoiceLeave.current) return false;
      afterVoiceLeave.current = { then, onDropped };
      setVoiceLeaveRequest((request) => request + 1);
      return true;
    },
    [recordingNow],
  );
  const onVoiceLeaveDropped = useCallback(() => {
    const waiting = afterVoiceLeave.current;
    afterVoiceLeave.current = undefined;
    waiting?.onDropped?.();
  }, []);
  useImperativeHandle(leaveGate, () => ({ requestLeave: leaveYourVoice }), [
    leaveYourVoice,
  ]);
  const onVoiceLeaveAllowed = useCallback(() => {
    const waiting = afterVoiceLeave.current;
    afterVoiceLeave.current = undefined;
    waiting?.then();
  }, []);

  const hasChangedSettings =
    settings.hasUnsavedChanges ||
    listening.changeCount > 0 ||
    commandKeys.changeCount > 0 ||
    assistantWindow.changeCount > 0;
  // A report that is typed and not sent: Save cannot send it, so it leads there.
  const [unsentReport, setUnsentReport] = useState<FeedbackKind>();
  const hasUnsavedChanges = hasChangedSettings || unsentReport !== undefined;
  const saving =
    settings.saving ||
    listening.saving ||
    commandKeys.saving ||
    assistantWindow.saving;
  useEffect(
    () => onUnsavedChanges?.(hasUnsavedChanges),
    [hasUnsavedChanges, onUnsavedChanges],
  );

  // A request to leave from outside asks the same question as Esc does.
  const [seenLeaveRequest, setSeenLeaveRequest] = useState(leaveRequest);
  useEffect(() => {
    if (leaveRequest === seenLeaveRequest) return;
    setSeenLeaveRequest(leaveRequest);
    if (hasUnsavedChanges) setAsking(true);
  }, [leaveRequest, seenLeaveRequest, hasUnsavedChanges]);

  // Esc clears a search first, then leaves; unsaved changes ask first.
  useEffect(() => {
    if (!active || asking) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      if (search) setSearch("");
      // The accent's page goes back to its group first.
      else if (accentShown) setAccentPageOpen(false);
      // The phone's page "Your voice" goes back to the Voice list first, and
      // so does its page "Listening".
      else if (yourVoiceOnPhone && voiceShown && voicePage === "your_voice")
        leaveYourVoice(() => setChosenVoicePage(undefined));
      else if (phoneSettingsApi && voicePage === "listening")
        setChosenVoicePage(undefined);
      else if (webAppListeningOnPhone && !onList && isAtListening)
        backToVoiceNow.current();
      // A narrow page goes back to the list first. What was changed stays.
      else if (narrow && !onList) leaveYourVoice(backToGroups);
      else if (saving) return;
      else if (hasUnsavedChanges) leaveYourVoice(() => setAsking(true));
      else leaveYourVoice(() => onLeave?.());
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    active,
    asking,
    search,
    accentShown,
    saving,
    hasUnsavedChanges,
    onLeave,
    yourVoiceOnPhone,
    voiceShown,
    phoneSettingsApi,
    webAppListeningOnPhone,
    isAtListening,
    voicePage,
    leaveYourVoice,
    narrow,
    onList,
    backToGroups,
  ]);

  // After a Save from the leave sheet: leave only when nothing was refused or kept back.
  useEffect(() => {
    if (!leaveAfterSave || saving) return;
    setLeaveAfterSave(false);
    if (settings.notSaved.length === 0 && !hasUnsavedChanges) onLeave?.();
    else onStay?.();
  }, [
    leaveAfterSave,
    saving,
    settings.notSaved,
    hasUnsavedChanges,
    onLeave,
    onStay,
  ]);

  const changedLabels = settingDefinitions
    .filter((definition) => definition.setting_key in settings.draft)
    .map((definition) => definition.label);
  if (listening.changeCount > 0) changedLabels.push("Listening");
  if (commandKeys.changeCount > 0) changedLabels.push("Shortcuts");
  if (assistantWindow.changeCount > 0) changedLabels.push("Assistant window");
  if (unsentReport) changedLabels.push("Your report");

  // A key can go from push-to-talk to a command or back in one Save: the page
  // that gives it up is saved first.
  const saveKeys = async () => {
    const listeningFirst = Object.values(commandKeys.draft).some(
      (key) =>
        !!key &&
        listening.saved?.pushToTalkKeys.some(
          (talkKey) => talkKey === key || sharesAChord(talkKey, key),
        ),
    );
    const saveListening = async () =>
      listening.changeCount > 0 ? listening.save() : true;
    const early = listeningFirst ? await saveListening() : true;
    const commandsOk =
      commandKeys.changeCount > 0 ? await commandKeys.save() : true;
    const late = listeningFirst ? true : await saveListening();
    return early && commandsOk && late;
  };
  const saveAll = async () => {
    const [settingsOk, keysOk, windowOk] = await Promise.all([
      settings.changeCount > 0 ? settings.save() : true,
      saveKeys(),
      assistantWindow.changeCount > 0 ? assistantWindow.save() : true,
    ]);
    return settingsOk && keysOk && windowOk;
  };
  const discardSettings = () => {
    settings.discard();
    setDiscards((count) => count + 1);
  };
  const discardAll = () => {
    discardSettings();
    listening.discard();
    commandKeys.discard();
    assistantWindow.discard();
  };
  const shortcutsShown =
    !!commandKeysApi && !search.trim() && chosenGroupId === "shortcuts";
  const windowPageShown =
    !!assistantWindowApi &&
    !search.trim() &&
    chosenGroupId === "assistant_window";
  // A hidden page, or settings that are not active, must not keep recording.
  const yourVoiceActive =
    active && voiceShown && !listOnly && voicePage === "your_voice";
  const aboutShown = !search.trim() && chosenGroupId === "about";
  // A search finds "Dangerous actions" by its name and by what it offers here.
  const dangerFound =
    !!dangerous &&
    dangerSearchTexts(dangerous).some((text) => matches(text, search));
  const dangerShown = search.trim() ? dangerFound : chosenGroupId === "danger";

  const severalAssistants = assistants.length > 1;
  // A search filters on the label and the sentence of a setting.
  const found = useMemo(
    () =>
      settingDefinitions.filter(
        (definition) =>
          (!!accent || definition.setting_key !== "accent") &&
          (householdDevices.devices.length > 0 ||
            householdDevices.notLoaded ||
            definition.setting_key !== sayMoreSetting) &&
          (severalAssistants ||
            !assistantSettings.includes(definition.setting_key)) &&
          (showOpeningScreen || definition.setting_key !== "opening_screen") &&
          (showVibration || definition.setting_key !== "vibration") &&
          !(
            hideDesktopOnly && desktopOnlySettings.has(definition.setting_key)
          ) &&
          !(hideSounds && definition.group_id === "sound") &&
          (!search.trim() ||
            matches(definition.label, search) ||
            matches(definition.description, search)),
      ),
    [
      search,
      accent,
      severalAssistants,
      showOpeningScreen,
      showVibration,
      hideDesktopOnly,
      hideSounds,
      householdDevices,
    ],
  );
  const talksTo = severalAssistants
    ? found.find(
        (definition) => definition.setting_key === "push_to_talk_assistant_id",
      )
    : undefined;
  const notices = (
    <>
      {cardTextApi ? (
        <NewSignInBanner api={cardTextApi} active={active} />
      ) : null}
      <SettingNotices
        settings={settings}
        assistants={assistants}
        householdDevices={householdDevices.devices}
      />
    </>
  );
  const allChangeCount =
    settings.changeCount +
    listening.changeCount +
    commandKeys.changeCount +
    assistantWindow.changeCount;
  // The Microphone row is local to the desktop, so it is not in the
  // catalogue; the same search filters it.
  const microphoneFound =
    !!microphoneApi &&
    !hideDesktopOnly &&
    (!search.trim() || matches("Microphone", search));
  // The rows of the cards are local too.
  const cardTextFound =
    !!cardTextApi &&
    (!search.trim() ||
      cardTextSearchTexts.some((text) => matches(text, search)));
  // The same for the switch of the browser's notifications.
  const systemNotificationsFound =
    systemNotificationsState !== "unavailable" &&
    (!search.trim() ||
      Object.values(systemNotificationsWords).some((text) =>
        matches(text, search),
      ));
  // The same for a phone's own row.
  const doNotDisturbFound =
    !!phoneSettingsApi &&
    (!search.trim() ||
      matches(doNotDisturbWords.title, search) ||
      matches(doNotDisturbWords.description, search));
  const aboutYouFound =
    !!onOpenAboutYou &&
    (!search.trim() ||
      Object.values(aboutYouWords).some((text) => matches(text, search)));
  const updatesFound =
    !!appUpdate &&
    (!search.trim() ||
      updateSearchTexts(appUpdate).some((text) => matches(text, search)));
  // Voice holds the listening page and About the licences; a search does not
  // look through either.
  const visibleGroups = settingsGroups.filter((group) =>
    group.group_id === "voice"
      ? voiceGroupShown && !search.trim()
      : group.group_id === "shortcuts"
        ? !!commandKeysApi && !search.trim()
        : group.group_id === "assistant_window"
          ? !!assistantWindowApi && !search.trim()
          : group.group_id === "feedback"
            ? !!feedback && (!search.trim() || feedbackShown.length > 0)
            : group.group_id === "about"
              ? !search.trim()
              : group.group_id === "danger"
                ? dangerFound
                : group.group_id === "notifications"
                  ? cardTextFound || systemNotificationsFound
                  : group.group_id === "about_you"
                    ? aboutYouFound
                    : group.group_id === "updates"
                      ? updatesFound
                      : found.some(
                          (definition) =>
                            definition.group_id === group.group_id,
                        ) ||
                        (group.group_id === "sound" &&
                          (microphoneFound || doNotDisturbFound)),
  );
  // While searching, every group that has a hit is shown; otherwise the chosen one.
  const shownGroups = search.trim()
    ? visibleGroups
    : settingsGroups.filter((group) => group.group_id === chosenGroupId);

  const shownValue = (settingKey: string): SettingValue => {
    if (settingKey in settings.draft) return settings.draft[settingKey];
    return (
      settings.saved.find((saved) => saved.setting_key === settingKey)?.value ??
      settingDefinitions.find((d) => d.setting_key === settingKey)?.starts_as ??
      false
    );
  };

  const line = (listed: SettingDefinition) => {
    const value = shownValue(listed.setting_key);
    const definition = withAssistants(listed, assistants, value);
    const changed = definition.setting_key in settings.draft;
    if (definition.setting_key === "accent" && accent) {
      return (
        <AccentRow
          key={definition.setting_key}
          value={value}
          householdAccent={accent.householdAccent}
          changed={changed}
          onClick={() => {
            // Also from a search, which closes the page.
            setSearch("");
            setChosenGroupId("look");
            setAccentPageOpen(true);
            showPage();
          }}
        />
      );
    }
    if (definition.choices) {
      return (
        <SettingsField
          key={definition.setting_key}
          label={definition.label}
          changed={changed}
          className="px-pad py-3"
        >
          {definition.menu ? (
            <Select
              aria-label={definition.label}
              options={definition.choices}
              value={String(value)}
              onValueChange={(next) =>
                settings.change(definition.setting_key, next)
              }
            />
          ) : (
            <Segmented
              aria-label={definition.label}
              block
              options={definition.choices}
              value={String(value)}
              onValueChange={(next) =>
                settings.change(definition.setting_key, next)
              }
            />
          )}
        </SettingsField>
      );
    }
    return (
      <Setting
        key={definition.setting_key}
        title={definition.label}
        description={definition.description}
        changed={changed}
      >
        <Toggle
          aria-label={definition.label}
          checked={value === true}
          onCheckedChange={(next) =>
            settings.change(definition.setting_key, next)
          }
        />
      </Setting>
    );
  };

  const webAppListeningPage = (setup: WebAppListeningSetup) => (
    <WebAppListeningPage
      setup={setup}
      voiceRecorded={voiceRecorded}
      onRecordVoice={
        yourVoice ? () => setChosenVoicePage("your_voice") : undefined
      }
    />
  );

  const playingDock = playingRow ? (
    <div className="flex-none pt-2 pr-[calc(var(--s-3)+var(--safe-right,0px))] pb-[calc(var(--s-3)+var(--safe-bottom,0px))] pl-[calc(var(--s-3)+var(--safe-left,0px))]">
      {playingRow}
    </div>
  ) : null;

  if (settings.loading) return null;
  if (settings.loadError)
    return (
      <div className="flex h-dvh w-full flex-col justify-between pt-[var(--safe-top,0px)]">
        <Banner kind="error">The settings could not be loaded.</Banner>
        {playingDock}
      </div>
    );

  // The phone app has the top bar for the way back, the desktop a link, and so
  // has a web app, whatever device it is on.
  const accentOnPhone =
    accentShown && accent?.device !== "desktop" && !ownWindow;
  const accentValue = shownValue("accent");
  // A page inside a group has a way back of its own, to that group.
  const backShown =
    narrow &&
    !onList &&
    !search &&
    !accentShown &&
    !reportPage &&
    !(yourVoiceOnPhone && voiceShown && voicePage === "your_voice") &&
    !(webAppListeningOnPhone && isAtListening);

  const searchFor = (next: string) => {
    // Narrow, the search is on the list: clearing it shows that.
    if (narrow) showList();
    if (!next.trim()) return setSearch(next);
    setAccentPageOpen(false);
    setReportPage(undefined);
    leaveYourVoice(() => setSearch(next));
  };
  const openGroup = (groupId: string) =>
    leaveYourVoice(() => {
      setSearch("");
      setAccentPageOpen(false);
      setReportPage(undefined);
      // The group opens on its list, as its address says.
      if (isAtListening) setChosenVoicePage(undefined);
      setChosenGroupId(groupId);
      showPage();
    });
  const noGroup =
    visibleGroups.length === 0 ? (
      <p className="m-[0] type-label text-text-2">
        <Icon icon={MagnifyingGlass} small /> No setting matches.
      </p>
    ) : null;
  // A window of its own is laid out like the admin panel: the side bar and the
  // page are two panels on the backdrop. Narrow it shows one thing at a time.
  const inPanels = ownWindow !== undefined && !narrow;
  // The same element at every width: another one would drop typed words.
  const Ground = ownWindow ? Backdrop : "div";
  const pageDock =
    listOnly || voiceShown || shortcutsShown || windowPageShown ? null : (
      <SaveDock className={saveDockClear}>
        <SaveBar
          changeCount={settings.changeCount}
          saving={settings.saving}
          onSave={settings.save}
          onDiscard={discardSettings}
        />
      </SaveDock>
    );

  return (
    <Ground
      className="relative flex h-dvh min-h-[0] w-full flex-col"
      style={ownWindow && narrow ? { background: "var(--bg)" } : undefined}
    >
      {/* Over the whole window: the menu and the page both move down. */}
      {appUpdateApi && appUpdate ? (
        <BannerSlot open={!!appUpdate.offered} className="relative flex-none">
          <Banner
            kind="news"
            action={
              <Button
                kind="primary"
                size="small"
                onClick={() => {
                  appUpdateApi
                    .openUpdateScreen()
                    .catch((error) =>
                      console.warn("settings: no update screen", error),
                    );
                }}
              >
                Upgrade
              </Button>
            }
          >
            Heem {appUpdate.offered?.version} is ready
          </Banner>
        </BannerSlot>
      ) : null}
      <div
        className={`relative box-border flex min-h-[0] w-full flex-1 flex-col md:flex-row ${
          inPanels
            ? "gap-3 p-3"
            : "pt-[var(--safe-top,0px)] pr-[var(--safe-right,0px)] pb-[var(--safe-bottom,0px)] pl-[var(--safe-left,0px)]"
        } ${
          // The row below is then what keeps clear of the system bar.
          playingRow ? "[--safe-bottom:0px]" : ""
        }`}
      >
        {/* First column: the groups, with the search. */}
        {inPanels ? (
          <nav
            ref={groupsNav}
            aria-label="Settings groups"
            className="flex min-h-[0] flex-none flex-col gap-2"
          >
            {ownWindow.onBack ? (
              <BackLink
                className="flex-none self-start px-3"
                onClick={ownWindow.onBack}
              >
                Back
              </BackLink>
            ) : null}
            <SideBar
              className="min-h-[0] flex-1!"
              searchPlaceholder="Search settings"
              searchValue={search}
              onSearchChange={searchFor}
              selectedId={search.trim() ? undefined : chosenGroupId}
              onSelect={openGroup}
              groups={[
                {
                  id: "settings",
                  label: "Settings",
                  entries: visibleGroups.map((group) => ({
                    id: group.group_id,
                    label: group.label,
                    icon: group.icon,
                  })),
                },
              ]}
              abovePerson={noGroup}
              person={ownWindow.person}
              version={version}
            />
          </nav>
        ) : (
          <nav
            ref={groupsNav}
            aria-label="Settings groups"
            // Narrow, a page has the whole window: the list is a page of its own.
            className={`${narrow && !onList && !search ? "hidden" : "flex"} w-full flex-col gap-3 border-line p-4 md:w-(--side-w) md:border-r md:border-solid ${sideWidth} ${
              listOnly ? "min-h-[0] flex-1 overflow-y-auto" : "flex-none"
            } ${listOnly && allChangeCount > 0 ? saveRoom : ""}`}
          >
            {listOnly ? (
              <>
                {ownWindow?.hasBackOnList && ownWindow.onBack ? (
                  <BackLink
                    className="min-h-control self-start"
                    onClick={ownWindow.onBack}
                  >
                    Back
                  </BackLink>
                ) : null}
                <h1 className="type-title m-[0] text-text">Settings</h1>
                {notices}
              </>
            ) : null}
            <Search
              aria-label="Search settings"
              placeholder="Search settings"
              value={search}
              onValueChange={searchFor}
            />
            <List className={narrow && !listOnly ? "hidden" : undefined}>
              {visibleGroups.map((group) => (
                <button
                  key={group.group_id}
                  type="button"
                  data-chosen-group={
                    group.group_id === chosenGroupId ? "" : undefined
                  }
                  aria-current={
                    !narrow &&
                    !search.trim() &&
                    group.group_id === chosenGroupId
                      ? "true"
                      : undefined
                  }
                  onClick={() => openGroup(group.group_id)}
                  className={`type-body flex min-h-row w-full cursor-pointer items-center rounded-md border-0 px-pad text-left text-text ${
                    !narrow &&
                    !search.trim() &&
                    group.group_id === chosenGroupId
                      ? "bg-accent/15"
                      : "bg-transparent"
                  }`}
                >
                  <span className="min-w-[0] flex-1">{group.label}</span>
                  {narrow ? (
                    <span className="flex flex-none text-text-3">
                      <Icon icon={CaretRight} small />
                    </span>
                  ) : null}
                </button>
              ))}
            </List>
            {noGroup}
            {version && (listOnly || !narrow) ? (
              <VersionLine {...version} className="mt-auto" />
            ) : null}
          </nav>
        )}
        {backShown ? (
          <div ref={backToList} className="flex flex-none px-4 pt-3">
            <BackLink
              className="min-h-control"
              onClick={() => leaveYourVoice(backToGroups)}
            >
              Settings
            </BackLink>
          </div>
        ) : null}
        {/* Hidden, not taken away, on the list: typed words stay. */}
        <div
          className={
            listOnly
              ? "hidden"
              : inPanels
                ? "relative flex min-h-[0] min-w-[0] flex-1 overflow-hidden rounded-lg bg-bg"
                : "contents"
          }
        >
          {shortcutsShown ? (
            <div className="relative flex min-h-[0] min-w-[0] flex-1 flex-col">
              <ShortcutsPage
                commandKeys={commandKeys}
                pushToTalkKeys={listening.shown?.pushToTalkKeys ?? []}
                notices={notices}
                changeCount={allChangeCount}
              />
              <SaveDock className={saveDockClear}>
                <SaveBar
                  changeCount={allChangeCount}
                  saving={saving}
                  onSave={() => void saveAll()}
                  onDiscard={discardAll}
                />
              </SaveDock>
            </div>
          ) : null}
          {windowPageShown ? (
            <div className="relative flex min-h-[0] min-w-[0] flex-1 flex-col">
              <AssistantWindowPage
                draft={assistantWindow}
                notices={notices}
                changeCount={allChangeCount}
              />
              <SaveDock className={saveDockClear}>
                <SaveBar
                  changeCount={allChangeCount}
                  saving={saving}
                  onSave={() => void saveAll()}
                  onDiscard={discardAll}
                />
              </SaveDock>
            </div>
          ) : null}
          {voiceShown ? (
            <>
              {/* Second column: the Voice group's pages, one chosen. On the phone it is the whole list. */}
              <div className="flex w-full flex-none flex-col gap-3 p-4 md:w-[270px] md:border-line md:border-r md:border-solid">
                <span className="type-heading text-text">Voice</span>
                <List kind="inset">
                  {hideListening ? null : (
                    <Row
                      title="Listening"
                      selected={voicePage === "listening"}
                      onClick={() =>
                        leaveYourVoice(() => setChosenVoicePage("listening"))
                      }
                      end={
                        <RowValue>
                          {listening.shown?.alwaysListeningOn ? "On" : "Off"}
                        </RowValue>
                      }
                    />
                  )}
                  {phoneSettingsApi ? (
                    <Row
                      title="Listening"
                      selected={voicePage === "listening"}
                      onClick={() =>
                        leaveYourVoice(() => setChosenVoicePage("listening"))
                      }
                      end={
                        phoneListening.setting ? (
                          <RowValue>
                            {phoneListeningValue(
                              phoneListening.setting,
                              voiceRecorded === true,
                            )}
                          </RowValue>
                        ) : undefined
                      }
                    />
                  ) : null}
                  {webAppListening ? (
                    <Row
                      title="Listening"
                      selected={voicePage === "listening"}
                      onClick={() =>
                        leaveYourVoice(() => setChosenVoicePage("listening"))
                      }
                      end={
                        hearsInView === undefined ? undefined : (
                          <RowValue>{hearsInView ? "On" : "Off"}</RowValue>
                        )
                      }
                    />
                  ) : null}
                  {yourVoice ? (
                    <Row
                      title="Your voice"
                      selected={voicePage === "your_voice"}
                      onClick={() => setChosenVoicePage("your_voice")}
                      end={
                        yourVoiceValue(yourVoiceKind) ? (
                          <RowValue>{yourVoiceValue(yourVoiceKind)}</RowValue>
                        ) : undefined
                      }
                    />
                  ) : null}
                </List>
              </div>
              {/* Third column: the page. */}
              {!hideListening && voicePage === "listening" ? (
                <div className="relative flex min-w-[0] flex-1 flex-col">
                  <ListeningPage
                    listening={listening}
                    notices={notices}
                    talksTo={talksTo ? line(talksTo) : undefined}
                    muteKey={
                      commandKeys.shown?.find(
                        ({ commandName }) => commandName === "toggle_mute",
                      )?.key
                    }
                    changeCount={allChangeCount}
                    voiceRecorded={voiceRecorded}
                    onRecordVoice={
                      yourVoice
                        ? () => setChosenVoicePage("your_voice")
                        : undefined
                    }
                  />
                  <SaveDock className={saveDockClear}>
                    <SaveBar
                      changeCount={allChangeCount}
                      saving={saving}
                      onSave={() => void saveAll()}
                      onDiscard={discardAll}
                    />
                  </SaveDock>
                </div>
              ) : null}
              {phoneSettingsApi && voicePage === "listening" ? (
                <div className="absolute inset-[0px] z-10 flex flex-col bg-bg">
                  <TopDock className="pt-[calc(0.75rem+var(--safe-top,0px))]! pr-[var(--safe-right,0px)] pl-[var(--safe-left,0px)]">
                    <div className="mx-3">
                      <TopBar
                        title="Listening"
                        backLabel="Voice"
                        onBack={() => setChosenVoicePage(undefined)}
                      />
                    </div>
                  </TopDock>
                  <div className={phonePageScroll}>
                    <TopRoom extra="var(--safe-top, 0px)">
                      <PhoneListeningPage
                        listening={phoneListening}
                        tablet={accent?.device === "tablet"}
                        voiceRecorded={voiceRecorded}
                        onRecordVoice={
                          yourVoice
                            ? () => setChosenVoicePage("your_voice")
                            : undefined
                        }
                      />
                    </TopRoom>
                  </div>
                </div>
              ) : null}
              {webAppListening && voicePage === "listening" ? (
                webAppListeningOnPhone ? (
                  <div className="absolute inset-[0px] z-10 flex flex-col bg-bg">
                    <TopDock className="pt-[calc(0.75rem+var(--safe-top,0px))]! pr-[var(--safe-right,0px)] pl-[var(--safe-left,0px)]">
                      <div className="mx-3">
                        <TopBar
                          title="Listening"
                          backLabel="Voice"
                          onBack={backToVoice}
                        />
                      </div>
                    </TopDock>
                    <div className={phonePageScroll}>
                      <TopRoom extra="var(--safe-top, 0px)">
                        {webAppListeningPage(webAppListening)}
                      </TopRoom>
                    </div>
                  </div>
                ) : (
                  <div className="relative flex min-h-[0] min-w-[0] flex-1 flex-col overflow-y-auto p-4">
                    <PageHead
                      path={["Settings", "Voice", "Listening"]}
                      title="Listening"
                    />
                    {webAppListeningPage(webAppListening)}
                  </div>
                )
              ) : null}
              {/* The page "Your voice" stays mounted while the group shows, so the
              list keeps its value. On the phone it opens over the list, with
              the back link "Voice". */}
              {yourVoice ? (
                <div
                  className={
                    voicePage !== "your_voice"
                      ? "hidden"
                      : yourVoiceOnPhone
                        ? "absolute inset-[0px] z-10 flex flex-col bg-bg"
                        : "relative flex min-w-[0] flex-1 flex-col"
                  }
                >
                  {yourVoiceOnPhone ? (
                    <TopDock className="pt-[calc(0.75rem+var(--safe-top,0px))]! pr-[var(--safe-right,0px)] pl-[var(--safe-left,0px)]">
                      <div className="mx-3">
                        <TopBar
                          title="Your voice"
                          backLabel="Voice"
                          onBack={() =>
                            leaveYourVoice(() => setChosenVoicePage(undefined))
                          }
                        />
                      </div>
                    </TopDock>
                  ) : null}
                  <div
                    className={
                      yourVoiceOnPhone
                        ? phonePageScroll
                        : "flex min-h-[0] flex-1 flex-col"
                    }
                  >
                    {yourVoiceOnPhone ? (
                      <TopRoom extra="var(--safe-top, 0px)">
                        <YourVoicePage
                          setup={yourVoice}
                          kind={yourVoiceKind}
                          onScreenKind={setYourVoiceKind}
                          active={yourVoiceActive}
                          leaveRequest={voiceLeaveRequest}
                          onLeaveAllowed={onVoiceLeaveAllowed}
                          onLeaveDropped={onVoiceLeaveDropped}
                        />
                      </TopRoom>
                    ) : (
                      <YourVoicePage
                        setup={yourVoice}
                        kind={yourVoiceKind}
                        onScreenKind={setYourVoiceKind}
                        active={yourVoiceActive}
                        leaveRequest={voiceLeaveRequest}
                        onLeaveAllowed={onVoiceLeaveAllowed}
                        onLeaveDropped={onVoiceLeaveDropped}
                        mutedNotice={
                          listening.saved?.muted ? (
                            <MutedBanner onUnmute={listening.unmute}>
                              The microphone is muted, so nothing can be
                              recorded.
                            </MutedBanner>
                          ) : undefined
                        }
                        microphonePicker={
                          microphoneApi ? (
                            <MicrophoneSetting api={microphoneApi} />
                          ) : undefined
                        }
                      />
                    )}
                  </div>
                </div>
              ) : null}
            </>
          ) : null}
          {aboutShown ? (
            <div
              className={`flex min-h-[0] min-w-[0] flex-1 flex-col gap-4 p-4 ${
                settings.changeCount > 0 ? saveRoom : ""
              }`}
            >
              {settings.saveError ? (
                <Banner kind="error">
                  Your changes were not saved. Try again.
                </Banner>
              ) : null}
              <Suspense fallback={null}>
                <AboutPage className="min-h-[0] flex-1" />
              </Suspense>
            </div>
          ) : null}
          {/* Second column: the group's settings. */}
          <div
            className={`${voiceShown || aboutShown || shortcutsShown || windowPageShown ? "hidden" : "flex"} min-h-[0] min-w-[0] flex-1 flex-col gap-6 overflow-y-auto p-6 ${
              settings.changeCount > 0 ? saveRoom : ""
            }`}
          >
            {accentOnPhone ? (
              <TopBar
                title="Accent"
                backLabel="Look"
                onBack={() => setAccentPageOpen(false)}
                className="flex-none"
              />
            ) : accentShown ? (
              <>
                <BackLink
                  className="self-start"
                  onClick={() => setAccentPageOpen(false)}
                >
                  Look
                </BackLink>
                <PageHead title="Accent" sentence="Only this device." />
              </>
            ) : reportPage &&
              feedback &&
              isReportInPage(feedback.deviceForm) ? null : (
              <PageHead
                title="Settings"
                sentence={
                  !search.trim() && chosenGroupId === "household_devices"
                    ? "Yours, the same on all your devices."
                    : "The settings of this device."
                }
              />
            )}
            {notices}
            {accentShown && accent ? (
              <DraftAccentPage
                key={discards}
                device={accent.device}
                previewTitle={accent.previewTitle}
                followed={accent}
                value={accentValue}
                changed={"accent" in settings.draft}
                onChange={(next) => settings.change("accent", next)}
              />
            ) : (
              shownGroups
                .filter(
                  (group) =>
                    group.group_id !== "feedback" &&
                    group.group_id !== "danger",
                )
                .map((group) =>
                  group.group_id === "household_devices" ? (
                    householdDevices.devices.length > 0 ||
                    householdDevices.notLoaded ? (
                      <HouseholdDevicesRows
                        key={group.group_id}
                        known={householdDevices}
                        saved={
                          settings.saved.find(
                            (setting) => setting.setting_key === sayMoreSetting,
                          )?.value
                        }
                        value={shownValue(sayMoreSetting)}
                        onChange={(next) =>
                          settings.change(sayMoreSetting, next)
                        }
                      />
                    ) : null
                  ) : (
                    <SettingsGroup key={group.group_id} heading={group.label}>
                      {found
                        .filter(
                          (definition) =>
                            definition.group_id === group.group_id,
                        )
                        .map(line)}
                      {group.group_id === "sound" &&
                      microphoneApi &&
                      microphoneFound ? (
                        <MicrophoneSetting
                          api={microphoneApi}
                          missing={missingSound(listening.saved)}
                        />
                      ) : null}
                      {group.group_id === "about_you" && onOpenAboutYou ? (
                        <AboutYouRow onOpen={onOpenAboutYou} />
                      ) : null}
                      {group.group_id === "notifications" && cardTextApi ? (
                        <CardTextSettings api={cardTextApi} />
                      ) : null}
                      {group.group_id === "notifications" &&
                      systemNotificationsApi &&
                      systemNotificationsFound ? (
                        <SystemNotificationsSetting
                          api={systemNotificationsApi}
                        />
                      ) : null}
                      {group.group_id === "updates" &&
                      appUpdateApi &&
                      appUpdate ? (
                        <UpdateRows api={appUpdateApi} status={appUpdate} />
                      ) : null}
                      {group.group_id === "sound" &&
                      phoneSettingsApi &&
                      doNotDisturbFound ? (
                        <>
                          <DoNotDisturbSetting api={phoneSettingsApi} />
                          <AlarmsHiddenRow api={phoneSettingsApi} />
                        </>
                      ) : null}
                    </SettingsGroup>
                  ),
                )
            )}
            {/* Stays mounted, so typed words stay while the settings are open. */}
            {feedback ? (
              <FeedbackSettings
                {...feedback}
                page={reportPage}
                onPageChange={openReportPage}
                shown={accentShown ? [] : feedbackShown}
                active={active && !asking}
                onUnsentChange={setUnsentReport}
              />
            ) : null}
            {dangerous ? (
              <div hidden={!dangerShown}>
                <DangerSettings {...dangerous} shown={dangerShown && active} />
              </div>
            ) : null}
          </div>
          {inPanels ? pageDock : null}
        </div>
        {listOnly ? (
          // The list belongs to no page: its bar holds every change.
          <SaveDock className={saveDockClear}>
            <SaveBar
              changeCount={allChangeCount}
              saving={saving}
              onSave={() => void saveAll()}
              onDiscard={discardAll}
            />
          </SaveDock>
        ) : inPanels ? null : (
          pageDock
        )}
      </div>
      {playingDock}
      <LeaveSheetLayer
        open={asking}
        changes={changedLabels}
        saveLabel={hasChangedSettings ? undefined : "Go to the report"}
        onSave={async () => {
          setAsking(false);
          // After a failed save, stay in Settings.
          const isSaved = !hasChangedSettings || (await saveAll());
          if (isSaved && !unsentReport) return setLeaveAfterSave(true);
          onStay?.();
          if (unsentReport) openReportPage(unsentReport);
        }}
        onDiscard={() => {
          setAsking(false);
          discardAll();
          onLeave?.();
        }}
        onStay={() => {
          setAsking(false);
          onStay?.();
        }}
      />
    </Ground>
  );
}

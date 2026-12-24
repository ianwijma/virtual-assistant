import { MagnifyingGlass } from "@heem/assets/icons";
import type { Bridge, DeviceForm, FeedbackKind } from "@heem/bridge";
import {
  DangerSettings,
  type DangerSettingsProps,
  DeviceAccentPage,
  dangerSearchTexts,
  type EnrolmentScreen,
  FeedbackSettings,
  feedbackRows,
} from "@heem/screens";
import {
  accentName,
  BackLink,
  Banner,
  Button,
  type DeviceKind,
  Dot,
  Icon,
  LeaveSheetLayer,
  List,
  PageHead,
  RefusedChange,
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
  saveRoom,
  Toggle,
  TopBar,
  TopDock,
  TopRoom,
} from "@heem/ui";
import {
  lazy,
  type ReactNode,
  type Ref,
  Suspense,
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from "react";
import type { FollowedAccent } from "../accent/useShownAccent";
import type { SettingsDraft } from "./draft";
import { ListeningPage } from "./ListeningPage";
import type { ListeningApi } from "./listening";
import type { ListeningDraft } from "./listeningDraft";
import { MicrophoneSetting } from "./MicrophoneSetting";
import type { MicrophoneApi } from "./microphone";
import {
  followHousehold,
  type SettingDefinition,
  type SettingsStore,
  type SettingValue,
  settingDefinitions,
  settingsGroups,
} from "./store";
import { useListening } from "./useListening";
import { useSettingsDraft } from "./useSettingsDraft";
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
  /** Filled with the leave gate while the view is mounted. */
  leaveGate?: Ref<SettingsLeaveGate>;
  /** The desktop's microphone choice, shown in the Sound group. Without it no Microphone row. */
  microphoneApi?: MicrophoneApi;
  /**
   * The accent of this device: its kind, the household's accent, and what the
   * device shows while it follows that. Without it no Accent row.
   */
  accent?: FollowedAccent & { device: Exclude<DeviceKind, "admin"> };
  /**
   * Told when the count of unsaved changes goes between none and some. The
   * shell's close event uses it to ask Save, Discard or Stay.
   */
  onUnsavedChanges?: (hasUnsavedChanges: boolean) => void;
  /** A draft to start with, for a preview. */
  initialDraft?: SettingsDraft;
  /** When false, the view ignores keys (it is hidden, or the card list is open). */
  active?: boolean;
  /** Called when the person leaves Settings. */
  onLeave?: () => void;
  /**
   * A count that goes up when something else asks to leave (a click away from
   * the launcher): with unsaved changes the view asks Save, Discard or Stay.
   */
  leaveRequest?: number;
  /** The person chose Stay on the leave sheet. */
  onStay?: () => void;
  /** The listening setting of this desktop. */
  listeningApi: ListeningApi;
  /** A listening draft to start with, for a preview. */
  initialListeningDraft?: ListeningDraft;
  /** The group to open at start, for a preview. */
  initialGroupId?: string;
  /**
   * Leave out the Listening page of the Voice group (the phone has no
   * listening commands); the listening api is then never called.
   */
  hideListening?: boolean;
  /**
   * The page "Your voice" in the Voice group. Without it there is no such
   * page (the launcher's settings leave it out).
   */
  yourVoice?: YourVoiceSetup;
  /**
   * A count that goes up when something else asks for the page "Your voice"
   * (the cards in the assistant's area): the view then shows that page.
   */
  openYourVoiceRequest?: number;
  /** Show the "Opens on" row. The phone only; the desktop leaves it out. */
  showOpeningScreen?: boolean;
  /** Show the "Vibration" row. A phone only: not a tablet, not the desktop. */
  showVibration?: boolean;
  /** Leave out settings for a desktop only (the phone has no launcher). */
  hideDesktopOnly?: boolean;
  /** The small row of what plays, under the page and in a place of its own. */
  playingRow?: ReactNode;
  /**
   * The group "Feedback", to report a bug or suggest a feature. Without it
   * there is no such group. `open` is false once the person left the settings.
   */
  feedback?: { bridge: Bridge; deviceForm: DeviceForm; open?: boolean };
  /**
   * What "Reset this app" and "Sign out" need. Without it there is no group
   * "Dangerous actions" (the launcher's settings leave it out).
   */
  dangerous?: Omit<DangerSettingsProps, "shown">;
};

/**
 * The Save bar floats over the content with margins of its own; these keep
 * it off the system bars. They are 0 off the phone. (The root's own padding
 * does not move an absolutely placed child.)
 */
const saveDockClear =
  "mr-[var(--safe-right,0px)] mb-[var(--safe-bottom,0px)] ml-[var(--safe-left,0px)]";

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
  setAlways: () =>
    Promise.reject(new Error("Listening is not on this device.")),
  setKeys: () => Promise.reject(new Error("Listening is not on this device.")),
  onStatus: (_callback, onSubscribed) => {
    onSubscribed?.();
    return () => {};
  },
};

// The About page holds the long licence list: its code and data load when it opens.
const AboutPage = lazy(() => import("./AboutPage"));

const matches = (text: string, search: string) =>
  text.toLowerCase().includes(search.trim().toLowerCase());

function describeValue(definition: SettingDefinition, value: SettingValue) {
  if (typeof value === "boolean") return value ? "On" : "Off";
  if (typeof value === "object") return "Own colours";
  return (
    definition.choices?.find((choice) => choice.value === value)?.label ?? value
  );
}

/**
 * The settings of this device: groups with a search, the group's settings,
 * and the Save bar. The third column (the chosen setting's page) is left out
 * for now.
 */
export function SettingsView({
  store,
  playingRow,
  leaveGate,
  onUnsavedChanges,
  initialDraft,
  active = true,
  onLeave,
  leaveRequest = 0,
  onStay,
  listeningApi,
  initialListeningDraft,
  initialGroupId,
  hideListening = false,
  showOpeningScreen = false,
  showVibration = false,
  hideDesktopOnly = false,
  microphoneApi,
  accent,
  yourVoice,
  openYourVoiceRequest = 0,
  feedback,
  dangerous,
}: SettingsViewProps) {
  const settings = useSettingsDraft(store, initialDraft, active);
  const listening = useListening(
    hideListening ? inertListeningApi : listeningApi,
    initialListeningDraft,
  );
  const [search, setSearch] = useState("");
  const [asking, setAsking] = useState(false);
  const [leaveAfterSave, setLeaveAfterSave] = useState(false);
  const [chosenGroupId, setChosenGroupId] = useState(
    initialGroupId ?? settingsGroups[0].group_id,
  );
  // The page of the Voice group that shows. The desktop starts on Listening;
  // the phone starts on the list, and "Your voice" opens a page of its own.
  const [chosenVoicePage, setChosenVoicePage] = useState<
    "listening" | "your_voice" | undefined
  >();
  const voicePage =
    chosenVoicePage ?? (hideListening ? undefined : "listening");
  const [yourVoiceKind, setYourVoiceKind] = useState<
    EnrolmentScreen["kind"] | undefined
  >();
  const voiceGroupShown = !hideListening || !!yourVoice;
  // The accent's page, in place of the Look group's settings.
  const [accentPageOpen, setAccentPageOpen] = useState(false);
  // Raised by Discard, so the accent's page starts again from what is saved.
  const [discards, setDiscards] = useState(0);
  const accentShown =
    !!accent && accentPageOpen && !search.trim() && chosenGroupId === "look";
  // The page of a report, in place of the Feedback group's rows.
  const [reportPage, setReportPage] = useState<FeedbackKind>();
  const openReportPage = useCallback((page: FeedbackKind | undefined) => {
    if (page) {
      // Also from a search, which closes the page.
      setSearch("");
      setChosenGroupId("feedback");
    }
    setReportPage(page);
  }, []);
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
  }, [openYourVoiceRequest, seenYourVoiceRequest]);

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

  const hasUnsavedChanges =
    settings.hasUnsavedChanges || listening.changeCount > 0;
  const saving = settings.saving || listening.saving;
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
      // The phone's page "Your voice" goes back to the Voice list first.
      else if (yourVoice?.app === "phone" && voicePage === "your_voice")
        leaveYourVoice(() => setChosenVoicePage(undefined));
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
    yourVoice?.app,
    voicePage,
    leaveYourVoice,
  ]);

  // After a Save from the leave sheet: leave only when nothing was refused or kept back.
  useEffect(() => {
    if (!leaveAfterSave || saving) return;
    setLeaveAfterSave(false);
    if (settings.notSaved.length === 0 && !hasUnsavedChanges) onLeave?.();
  }, [leaveAfterSave, saving, settings.notSaved, hasUnsavedChanges, onLeave]);

  const changedLabels = settingDefinitions
    .filter((definition) => definition.setting_key in settings.draft)
    .map((definition) => definition.label);
  if (listening.changeCount > 0) changedLabels.push("Listening");

  const saveAll = async () => {
    const [settingsOk, listeningOk] = await Promise.all([
      settings.changeCount > 0 ? settings.save() : true,
      listening.changeCount > 0 ? listening.save() : true,
    ]);
    return settingsOk && listeningOk;
  };
  const discardSettings = () => {
    settings.discard();
    setDiscards((count) => count + 1);
  };
  const discardAll = () => {
    discardSettings();
    listening.discard();
  };
  const voiceShown =
    voiceGroupShown && !search.trim() && chosenGroupId === "voice";
  const yourVoiceOnPhone = yourVoice?.app === "phone";
  // A hidden page, or settings that are not active, must not keep recording.
  const yourVoiceActive = active && voiceShown && voicePage === "your_voice";
  const aboutShown = !search.trim() && chosenGroupId === "about";
  // A search finds "Dangerous actions" by its name and by what it offers here.
  const dangerFound =
    !!dangerous &&
    dangerSearchTexts(dangerous).some((text) => matches(text, search));
  const dangerShown = search.trim() ? dangerFound : chosenGroupId === "danger";

  // A search filters on the label and the sentence of a setting.
  const found = useMemo(
    () =>
      settingDefinitions.filter(
        (definition) =>
          (!!accent || definition.setting_key !== "accent") &&
          (showOpeningScreen || definition.setting_key !== "opening_screen") &&
          (showVibration || definition.setting_key !== "vibration") &&
          !(
            hideDesktopOnly && definition.setting_key === "see_through_launcher"
          ) &&
          (!search.trim() ||
            matches(definition.label, search) ||
            matches(definition.description, search)),
      ),
    [search, accent, showOpeningScreen, showVibration, hideDesktopOnly],
  );
  // The Microphone row is local to the desktop, so it is not in the
  // catalogue; the same search filters it.
  const microphoneFound =
    !!microphoneApi &&
    !hideDesktopOnly &&
    (!search.trim() || matches("Microphone", search));
  // Voice holds the listening page and About the licences; a search does not
  // look through either.
  const visibleGroups = settingsGroups.filter((group) =>
    group.group_id === "voice"
      ? voiceGroupShown && !search.trim()
      : group.group_id === "feedback"
        ? !!feedback && (!search.trim() || feedbackShown.length > 0)
        : group.group_id === "about"
          ? !search.trim()
          : group.group_id === "danger"
            ? dangerFound
            : found.some(
                (definition) => definition.group_id === group.group_id,
              ) ||
              (group.group_id === "sound" && microphoneFound),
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

  const line = (definition: SettingDefinition) => {
    const value = shownValue(definition.setting_key);
    const changed = definition.setting_key in settings.draft;
    if (definition.setting_key === "accent" && accent) {
      return (
        <Row
          key={definition.setting_key}
          title={
            <span className="flex items-center gap-2">
              {definition.label}
              {changed ? <Dot kind="accent" label="Changed" /> : null}
            </span>
          }
          onClick={() => {
            // Also from a search, which closes the page.
            setSearch("");
            setChosenGroupId("look");
            setAccentPageOpen(true);
          }}
          end={
            <RowValue>
              {value === followHousehold
                ? `Follows the household (${
                    accent.householdAccent.name === "own"
                      ? "Own colours"
                      : accentName(accent.householdAccent.name)
                  })`
                : describeValue(definition, value)}
            </RowValue>
          }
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

  const playingDock = playingRow ? (
    <div className="flex-none pt-2 pr-[calc(var(--s-3)+var(--safe-right,0px))] pb-[calc(var(--s-3)+var(--safe-bottom,0px))] pl-[calc(var(--s-3)+var(--safe-left,0px))]">
      {playingRow}
    </div>
  ) : null;

  if (settings.loading) return null;
  if (settings.loadError)
    return (
      <div className="flex h-dvh w-full flex-col justify-between">
        <Banner kind="error">The settings could not be loaded.</Banner>
        {playingDock}
      </div>
    );

  // The phone app has the top bar for the way back, the desktop a link.
  const accentOnPhone = accentShown && accent?.device !== "desktop";
  const accentValue = shownValue("accent");

  return (
    <div className="relative flex h-dvh min-h-[0] w-full flex-col">
      <div
        className={`relative box-border flex min-h-[0] w-full flex-1 flex-col md:flex-row pt-[var(--safe-top,0px)] pr-[var(--safe-right,0px)] pb-[var(--safe-bottom,0px)] pl-[var(--safe-left,0px)] ${
          // The row below is then what keeps clear of the system bar.
          playingRow ? "[--safe-bottom:0px]" : ""
        }`}
      >
        {/* First column: the groups, with the search. */}
        <nav
          aria-label="Settings groups"
          // On a narrow phone the accent's page is a page of its own.
          className={`${accentOnPhone ? "hidden md:flex" : "flex"} w-full flex-none flex-col gap-3 border-line border-b border-solid p-4 md:w-(--side-w) md:border-r md:border-b-0 ${sideWidth}`}
        >
          <Search
            aria-label="Search settings"
            placeholder="Search settings"
            value={search}
            onValueChange={(next) => {
              if (!next.trim()) return setSearch(next);
              setAccentPageOpen(false);
              setReportPage(undefined);
              leaveYourVoice(() => setSearch(next));
            }}
          />
          <List>
            {visibleGroups.map((group) => (
              <button
                key={group.group_id}
                type="button"
                aria-current={
                  !search.trim() && group.group_id === chosenGroupId
                    ? "true"
                    : undefined
                }
                onClick={() =>
                  leaveYourVoice(() => {
                    setSearch("");
                    setAccentPageOpen(false);
                    setReportPage(undefined);
                    setChosenGroupId(group.group_id);
                  })
                }
                className={`type-body flex min-h-row w-full cursor-pointer items-center rounded-md border-0 px-pad text-left text-text ${
                  !search.trim() && group.group_id === chosenGroupId
                    ? "bg-accent/15"
                    : "bg-transparent"
                }`}
              >
                {group.label}
              </button>
            ))}
          </List>
          {visibleGroups.length === 0 ? (
            <p className="m-[0] type-label text-text-2">
              <Icon icon={MagnifyingGlass} small /> No setting matches.
            </p>
          ) : null}
        </nav>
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
                <ListeningPage listening={listening} />
                <SaveDock className={saveDockClear}>
                  <SaveBar
                    changeCount={listening.changeCount}
                    saving={listening.saving}
                    onSave={() => void listening.save()}
                    onDiscard={listening.discard}
                  />
                </SaveDock>
              </div>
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
                      ? "min-h-[0] flex-1 overflow-y-auto px-3"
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
          className={`${voiceShown || aboutShown ? "hidden" : "flex"} min-h-[0] min-w-[0] flex-1 flex-col gap-6 overflow-y-auto p-6 ${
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
          ) : reportPage && feedback?.deviceForm === "desktop" ? null : (
            <PageHead
              title="Settings"
              sentence="The settings of this device."
            />
          )}
          {settings.saveError ? (
            <Banner kind="error">
              Your changes were not saved. Try again.
            </Banner>
          ) : null}
          {settings.waiting.length > 0 ? (
            <Banner kind="warning">
              Waiting to send:{" "}
              {settings.waiting
                .map(
                  (key) =>
                    settingDefinitions.find((d) => d.setting_key === key)
                      ?.label ?? key,
                )
                .join(", ")}
              . Sent when the server can be reached.
            </Banner>
          ) : null}
          {settings.notSaved.map((entry) => {
            const settingKey = entry.change.setting_key;
            const definition = settingDefinitions.find(
              (candidate) => candidate.setting_key === settingKey,
            );
            if (!definition) return null;
            if (entry.kind === "denied") {
              return (
                <Banner
                  key={settingKey}
                  kind="error"
                  action={
                    <Button
                      size="small"
                      onClick={() => settings.dismissOne(settingKey)}
                    >
                      Dismiss
                    </Button>
                  }
                >
                  {definition.label} was not changed. You may not change this
                  setting.
                </Banner>
              );
            }
            return (
              <RefusedChange
                key={settingKey}
                plain
                icon={<Icon icon={MagnifyingGlass} small />}
                recordName={definition.label}
                // The refusal has no name yet: https://github.com/ianwijma/virtual-assistant/issues/158
                person="Another device"
                yours={describeValue(definition, entry.change.value)}
                stands={
                  entry.current === undefined
                    ? "No value"
                    : describeValue(definition, entry.current)
                }
                onKeep={() => settings.dismissOne(settingKey)}
                // Use mine: put the person's value back in the draft, based on the new version.
                onUseMine={() => {
                  settings.dismissOne(settingKey);
                  settings.change(settingKey, entry.change.value);
                }}
              />
            );
          })}
          {accentShown && accent ? (
            <DeviceAccentPage
              key={discards}
              device={accent.device}
              accent={
                accentValue === followHousehold
                  ? undefined
                  : typeof accentValue === "object"
                    ? { name: "own", colours: accentValue.colours }
                    : { name: String(accentValue) }
              }
              householdAccent={accent.householdAccent}
              accentWhenFollowing={accent.accentWhenFollowing}
              changed={"accent" in settings.draft}
              onAccentChange={(next) =>
                settings.change(
                  "accent",
                  !next
                    ? followHousehold
                    : next.name === "own" && next.colours
                      ? { kind: "own_accent", colours: next.colours }
                      : next.name,
                )
              }
            />
          ) : (
            shownGroups
              .filter(
                (group) =>
                  group.group_id !== "feedback" && group.group_id !== "danger",
              )
              .map((group) => (
                <SettingsGroup key={group.group_id} heading={group.label}>
                  {found
                    .filter(
                      (definition) => definition.group_id === group.group_id,
                    )
                    .map(line)}
                  {group.group_id === "sound" &&
                  microphoneApi &&
                  microphoneFound ? (
                    <MicrophoneSetting api={microphoneApi} />
                  ) : null}
                </SettingsGroup>
              ))
          )}
          {/* Stays mounted, so typed words stay while the settings are open. */}
          {feedback ? (
            <FeedbackSettings
              {...feedback}
              page={reportPage}
              onPageChange={openReportPage}
              shown={accentShown ? [] : feedbackShown}
              active={active && !asking}
            />
          ) : null}
          {dangerous ? (
            <div hidden={!dangerShown}>
              <DangerSettings {...dangerous} shown={dangerShown && active} />
            </div>
          ) : null}
        </div>
        {voiceShown ? null : (
          <SaveDock className={saveDockClear}>
            <SaveBar
              changeCount={settings.changeCount}
              saving={settings.saving}
              onSave={settings.save}
              onDiscard={discardSettings}
            />
          </SaveDock>
        )}
      </div>
      {playingDock}
      <LeaveSheetLayer
        open={asking}
        changes={changedLabels}
        onSave={async () => {
          setAsking(false);
          // After a failed save, stay in Settings.
          if (await saveAll()) setLeaveAfterSave(true);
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
    </div>
  );
}

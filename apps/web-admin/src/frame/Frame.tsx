import {
  Browser,
  Bug,
  Cpu,
  Desktop,
  Ear,
  Info,
  Key,
  ListMagnifyingGlass,
  Microphone,
  Palette,
  Plus,
  Receipt,
  Robot,
  ShieldCheck,
  SignOut as SignOutIcon,
  TerminalWindow,
  Users,
} from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import { AdminWaitLine, useHeemVersions, useRefreshCount } from "@heem/screens";
import {
  Avatar,
  Backdrop,
  BackLink,
  Banner,
  Button,
  Glass,
  Icon,
  LeaveSheetLayer,
  List,
  leaveSheets,
  Path,
  RoundButton,
  Row,
  Search,
  sheetsHoldInput,
  VersionLine,
} from "@heem/ui";
import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { MENU_PAGE, NEW_ITEM, type Place, pagePart, pathOf } from "../address";
import {
  ABOUT_YOU,
  AboutYouPage,
  createFakeAboutYouApi,
  createServerAboutYouApi,
} from "../pages/aboutYou";
import { AI_PROVIDERS_FORM, AiProvidersPage } from "../pages/ai";
import {
  type AiProvider,
  createFakeAiProvidersApi,
  createServerAiProvidersApi,
} from "../pages/ai/api";
import {
  ASSISTANT_FORMS,
  AssistantPage,
  AssistantsList,
  NEW_ASSISTANT,
} from "../pages/assistants";
import {
  type Assistant,
  createFakeAssistantsApi,
  createServerAssistantsApi,
} from "../pages/assistants/api";
import {
  createDevicesApi,
  DEVICE_FORMS,
  DevicePage,
  DevicesList,
  HOUSEHOLD_INVITE_FORM,
  HouseholdInviteSheet,
  useDevices,
  WaitingDevicePage,
} from "../pages/devices";
import {
  createFakeFeaturesInterface,
  createServerFeaturesInterface,
  SHOWN_PAGES,
} from "../pages/features";
import type { DraftActions } from "../pages/features/FeaturePage";
import { HelpPage } from "../pages/help";
import {
  createFakeHouseholdAccentApi,
  createServerHouseholdAccentApi,
} from "../pages/household/api";
import {
  APPEARANCE_FORM,
  HouseholdAppearancePage,
} from "../pages/household/HouseholdAppearancePage";
import {
  createFakeLogsApi,
  createServerLogsApi,
  LogsPage,
  type LogsView,
} from "../pages/logs";
import {
  ABOUT_YOU_DESTINATION,
  destinationsFor,
  HELP_DESTINATION,
  landingFor,
  OWN_SETTINGS,
  PROFILE,
} from "../pages/member/destinations";
import { MemberPage } from "../pages/member/MemberPage";
import { OWN_SETTINGS_FORM } from "../pages/member/OwnSettingsPage";
import {
  createPeopleApi,
  INVITE_FORM,
  InviteSheet,
  keptCredential,
  PeopleList,
  PersonPage,
  usePeople,
} from "../pages/people";
import { GoogleAccountsGroup } from "../pages/people/GoogleAccountsGroup";
import { SPEECH_FORM, SpeechPage } from "../pages/speech";
import {
  createFakeSpeechApi,
  createServerSpeechApi,
} from "../pages/speech/api";
import {
  createFakeVaultApi,
  createServerVaultApi,
  VAULT_FORM,
  VaultPage,
} from "../pages/vault";
import {
  createFakeVendorToolsApi,
  createServerVendorToolsApi,
  VENDOR_CODE_FORMS,
  VendorToolsPage,
} from "../pages/vendor-tools";
import {
  createFileReport,
  type FileReport,
  ReportSheet,
} from "../report/ReportSheet";
import {
  keepPageLocation,
  type Opened,
  type Person,
  peopleOf,
  signOut,
} from "../setup/firstRun";
import { OtherPersonLink } from "../setup/OtherPersonLink";
import { forgetTyped, keptFormAfter, keptTyped } from "../typed/keptTyped";
import {
  createMemberAiProvidersApi,
  createMemberSpeechApi,
} from "./memberApis";
import { PageScroll } from "./PageSaveBar";
import {
  loadOnPurpose,
  type UnsavedForm,
  UnsavedForms,
  useAskBeforeUnload,
  useFormOfPage,
} from "./unsavedForm";
import { useAddress } from "./useAddress";
import { PHONE_QUERY, useMedia } from "./useMedia";
import { useShownAccent } from "./useShownAccent";

// About is its own chunk: the licence list is large and is read only there.
const AboutPage = lazy(() =>
  import("../pages/about").then((page) => ({ default: page.AboutPage })),
);

/** An admin's pages. The server knows their addresses (`PANEL_PAGES`). */
export const DESTINATIONS = [
  { name: "People", icon: Users, summary: "The people of your household." },
  ABOUT_YOU_DESTINATION,
  { name: "Assistants", icon: Robot, summary: "The assistants you made." },
  { name: "Devices", icon: Desktop, summary: "The devices signed in." },
  { name: "Appearance", icon: Palette, summary: "How every device looks." },
  {
    name: "AI providers",
    icon: Cpu,
    summary: "What the assistants think with.",
  },
  {
    name: "AI tools",
    icon: TerminalWindow,
    summary: "Claude Code and Codex on the server.",
  },
  { name: "Speech", icon: Microphone, summary: "Listening and talking." },
  { name: "Vault", icon: Key, summary: "The secrets the server uses." },
  { name: "Summoning", icon: Ear, summary: "Why a device woke or not." },
  {
    name: "Requests",
    icon: ListMagnifyingGlass,
    summary: "Every request, step by step.",
  },
  {
    name: "Admin access",
    icon: ShieldCheck,
    summary: "Admins who read others' things.",
  },
  { name: "Audit", icon: Receipt, summary: "Every change of a setting." },
  ...SHOWN_PAGES.map((page) => ({
    name: page.title,
    icon: page.icon,
    summary: page.summary,
  })),
  HELP_DESTINATION,
  { name: "About", icon: Info, summary: "Licences of everything in Heem." },
];

const REPORT_WORDS = "Report a bug or idea";
const WEB_APP_WORDS = "Open web app";

/**
 * The server sends the page on to the household's address. `noopener`: the new
 * tab gets nothing of what this one stored, so no sign-in goes along.
 */
const openWebApp = () => window.open("/app/", "_blank", "noopener");

const LOGS_VIEWS: Record<string, LogsView | undefined> = {
  Summoning: "summoning",
  Requests: "requests",
  "Admin access": "access",
  Audit: "audit",
};

/** What the leave sheet says has changed, on a page that does not say it itself. */
const WHAT_CHANGED: Record<string, string | undefined> = {
  Speech: "Speech settings",
  "AI providers": "This provider",
  Appearance: "Household accent",
  Assistants: "This assistant",
  People: "This person",
  Devices: "This device",
  [OWN_SETTINGS]: "Your settings",
  [ABOUT_YOU]: "What assistants know about you",
};

const NARROW_QUERY = "(min-width: 600px) and (max-width: 1000px)";

/** The assistants of the list column and which one the page shows. */
function useAssistants(
  shown: boolean,
  bridge: Bridge,
  member: boolean,
  ownPerson: string | undefined,
  /** The assistant the address names, or `NEW_ITEM`. */
  openAtStart: string | undefined,
) {
  // The built panel talks to the real server; the dev mock keeps the fakes.
  // `DEV` is read here, not passed in, so a release build drops the fakes.
  // A member's page asks neither AI providers nor speech (the server refuses
  // them) and hides those fields, so inert APIs only fill the props.
  const [apis] = useState(() =>
    import.meta.env.DEV
      ? {
          assistantsApi: createFakeAssistantsApi(),
          aiProvidersApi: createFakeAiProvidersApi(),
          speechApi: createFakeSpeechApi(),
        }
      : {
          assistantsApi: createServerAssistantsApi(
            bridge,
            member ? ownPerson : undefined,
          ),
          aiProvidersApi: member
            ? createMemberAiProvidersApi()
            : createServerAiProvidersApi(bridge),
          speechApi: member
            ? createMemberSpeechApi()
            : createServerSpeechApi(bridge),
        },
  );
  const [assistants, setAssistants] = useState<Assistant[]>([]);
  const [providers, setProviders] = useState<AiProvider[]>([]);
  // After a reload the assistant with unsaved changes is open again.
  const [unsaved] = useState(() => keptFormAfter(ASSISTANT_FORMS));
  const start = openAtStart ?? unsaved;
  const [chosenId, setChosenId] = useState<string | undefined>(
    start === NEW_ASSISTANT ? undefined : start,
  );
  const [adding, setAdding] = useState(start === NEW_ASSISTANT);

  const reload = useCallback(async () => {
    const [listed, listedProviders] = await Promise.all([
      apis.assistantsApi.list(),
      member ? Promise.resolve([]) : apis.aiProvidersApi.list(),
    ]);
    setAssistants(listed);
    setProviders(listedProviders);
    // Removed elsewhere: its unsaved changes would open this place for ever.
    if (
      unsaved !== undefined &&
      unsaved !== NEW_ASSISTANT &&
      !listed.some((one) => one.assistantId === unsaved)
    ) {
      forgetTyped(ASSISTANT_FORMS + unsaved);
    }
  }, [apis, member, unsaved]);

  // Listed on each visit, so a changed AI provider shows.
  const refreshCount = useRefreshCount();
  useEffect(() => {
    if (shown) reload().catch(() => {});
  }, [shown, reload, refreshCount]);

  const chosen = assistants.find((one) => one.assistantId === chosenId);
  return {
    apis,
    assistants,
    providers,
    chosen,
    chosenId,
    adding,
    setChosenId,
    setAdding,
    reload,
  };
}

/** The admin panel: three columns, "Three columns, calmer". People, Devices and the Vault have content. */
export function Frame(props: { bridge: Bridge; opened: Opened }) {
  const { bridge, opened } = props;
  const onServer = !import.meta.env.DEV;
  const version = useHeemVersions(bridge);
  // The dev mock keeps what the set-up learned; the real server is asked.
  const mockPeople: Person[] =
    import.meta.env.DEV && opened.household ? peopleOf(opened.household) : [];
  const [vaultApi] = useState(() =>
    onServer
      ? createServerVaultApi(bridge)
      : createFakeVaultApi(["openrouter_api_key"]),
  );
  const [householdAccentApi] = useState(() =>
    import.meta.env.DEV
      ? createFakeHouseholdAccentApi()
      : createServerHouseholdAccentApi(bridge),
  );
  const [vendorToolsApi] = useState(() =>
    onServer ? createServerVendorToolsApi(bridge) : createFakeVendorToolsApi(),
  );
  const [logsApi] = useState(() =>
    onServer ? createServerLogsApi(bridge) : createFakeLogsApi(),
  );
  const [aboutYouApi] = useState(() =>
    import.meta.env.DEV
      ? createFakeAboutYouApi()
      : createServerAboutYouApi(bridge),
  );
  const [peopleApi] = useState(() =>
    createPeopleApi(bridge, { credential: keptCredential }),
  );
  const [devicesApi] = useState(() => createDevicesApi(bridge));
  const member = opened.role === "member";
  useShownAccent(bridge, opened.person, member);
  // A member gets only their own destinations; the server still judges every
  // request and leaves out what is not theirs. Profile and Settings have no
  // list column.
  const memberPage = (name: string) =>
    member && (name === PROFILE || name === OWN_SETTINGS);
  const destinations = destinationsFor(
    member ? "member" : "admin",
    DESTINATIONS,
  );
  /** The destination a place is on, when this person has it. */
  const destinationAt = (place: Place | undefined) =>
    destinations.find((one) => pagePart(one.name) === place?.page)?.name;
  // Where the address leads to: what it names wins over anything kept.
  const [start] = useState(() => {
    const destination = destinationAt(opened.place);
    return { destination, item: destination && opened.place?.item };
  });
  const startItemOf = (destination: string) =>
    start.destination === destination ? start.item : undefined;
  // Only an admin on the real server asks for the people and devices.
  const peopleState = usePeople(
    peopleApi,
    onServer && !member,
    startItemOf("People"),
  );
  const [sheet, setSheet] = useState<"person" | "device" | undefined>(() =>
    member
      ? undefined
      : keptTyped(INVITE_FORM)
        ? "person"
        : keptTyped(HOUSEHOLD_INVITE_FORM)
          ? "device"
          : undefined,
  );
  const [reporting, setReporting] = useState(false);
  // The dev mock keeps no report.
  const [fileReport] = useState<FileReport>(() =>
    onServer ? createFileReport(bridge) : async () => undefined,
  );
  const [signingOut, setSigningOut] = useState(false);
  const [signOutProblem, setSignOutProblem] = useState("");
  const phone = useMedia(PHONE_QUERY);
  const narrow = useMedia(NARROW_QUERY);
  // Without a place in the address: the page with unsaved changes, else the
  // landing place.
  const [unsavedDevice] = useState(() => keptFormAfter(DEVICE_FORMS));
  const [unsavedDestination] = useState(() => {
    if (keptFormAfter(ASSISTANT_FORMS) !== undefined) return "Assistants";
    if (member && keptTyped(OWN_SETTINGS_FORM)) return OWN_SETTINGS;
    if (!member) {
      if (keptTyped(AI_PROVIDERS_FORM)) return "AI providers";
      if (keptTyped(SPEECH_FORM)) return "Speech";
      if (keptTyped(APPEARANCE_FORM)) return "Appearance";
      if (keptTyped(VAULT_FORM)) return "Vault";
      if (keptFormAfter(VENDOR_CODE_FORMS) !== undefined) return "AI tools";
      if (keptTyped(HOUSEHOLD_INVITE_FORM)) return "Devices";
    }
    return unsavedDevice !== undefined ? "Devices" : undefined;
  });
  const landing = landingFor(member ? "member" : "admin");
  const [destination, setDestination] = useState(
    start.destination ?? unsavedDestination ?? landing,
  );
  // What is open on a page that brings its own list: a features page or a log.
  const [item, setItem] = useState(start.item);
  const openDestination = (name: string) => {
    setDestination(name);
    setItem(undefined);
  };
  // While the Devices destination is open, the waiting list is read again
  // every few seconds. A member reads only the devices list.
  const devicesState = useDevices(
    devicesApi,
    onServer && (!member || destination === "Devices"),
    destination === "Devices",
    member,
    startItemOf("Devices") ?? unsavedDevice,
  );
  // Removed elsewhere: its unsaved changes would open this place for ever.
  const { devices: listedDevices, setChosen: chooseDevice } = devicesState;
  useEffect(() => {
    if (
      unsavedDevice === undefined ||
      listedDevices.length === 0 ||
      listedDevices.some((one) => one.device === unsavedDevice && !one.revoked)
    )
      return;
    chooseDevice((now) => (now === unsavedDevice ? undefined : now));
    forgetTyped(DEVICE_FORMS + unsavedDevice);
  }, [unsavedDevice, listedDevices, chooseDevice]);
  // The connection was away: the lists are read again, and the page below
  // starts again. Never while something is being typed.
  const refreshCount = useRefreshCount();
  const { reload: reloadPeople } = peopleState;
  const { reload: reloadAllDevices } = devicesState;
  const refreshed = useRef(refreshCount);
  useEffect(() => {
    if (!onServer || refreshed.current === refreshCount) return;
    refreshed.current = refreshCount;
    if (!member) reloadPeople();
    reloadAllDevices();
  }, [onServer, member, refreshCount, reloadPeople, reloadAllDevices]);
  // The first admin is chosen on arrival (the mock's people, by email).
  const [mockChosen, setMockChosen] = useState<string | undefined>(
    mockPeople[0]?.email,
  );
  // On a phone one level shows at a time. Arrival shows the People list, or
  // what the address names.
  const [level, setLevel] = useState<"destinations" | "list" | "page">(() => {
    if (opened.place?.page === MENU_PAGE) return "destinations";
    if (start.destination !== undefined && !memberPage(start.destination)) {
      return start.item === undefined ? "list" : "page";
    }
    return member || unsavedDestination ? "page" : "list";
  });
  // The way back inside a features page that shows its own second level.
  const innerBack = useRef<(() => void) | null>(null);
  const mockPerson = mockPeople.find((one) => one.email === mockChosen);
  const { people, removed, chosen, setChosen } = peopleState;
  const person = [...people, ...removed].find((one) => one.id === chosen);

  const personId = onServer ? person?.id : mockPerson?.id;
  const hasPerson = onServer ? person !== undefined : mockPerson !== undefined;
  const known = onServer ? people.length > 0 : mockPeople.length > 0;

  // Only a signed-in browser of the real server has a device to remove.
  const signOutControl =
    onServer && opened.device !== undefined
      ? () =>
          leave(() => {
            setSigningOut(true);
            setSignOutProblem("");
            signOut(bridge, opened.device as string).then(
              () => {
                forgetTyped("");
                // Whoever signs in next starts at their own landing page.
                loadOnPurpose(() => window.location.replace("/"));
              },
              (error: Error) => {
                setSigningOut(false);
                setSignOutProblem(error.message);
              },
            );
          })
      : undefined;
  const signOutBanner = signOutProblem ? (
    <Banner kind="error">{signOutProblem}</Banner>
  ) : null;
  const shown = destinations.find((one) => one.name === destination);
  const assistants = useAssistants(
    destination === "Assistants",
    bridge,
    member,
    opened.person,
    startItemOf("Assistants"),
  );
  // Whether the assistant page shows unsaved changes (decision 296).
  const [pageChanged, setPageChanged] = useState(false);
  // Where the admin wanted to go, held while the leave sheet asks first.
  const [asking, setAsking] = useState<{
    go: () => void;
    /** What changed, when the page itself says it. */
    changes?: readonly string[];
    /** The form of a page that saves by itself. */
    form?: UnsavedForm;
  } | null>(null);
  const { form: openForm, tell: tellOfForm } = useFormOfPage();
  // Where to go once the save of such a form has ended well.
  const formWaiting = useRef<{ go: () => void; wasSaving: boolean } | null>(
    null,
  );
  // The same for a form that is empty before its answer comes.
  const answerWaiting = useRef<object | null>(null);
  useEffect(() => {
    const waiting = formWaiting.current;
    if (!waiting) return;
    if (openForm?.isSaving) {
      waiting.wasSaving = true;
      return;
    }
    // Still unsaved after its save: it failed, or something was typed since.
    if (openForm && !waiting.wasSaving) return;
    formWaiting.current = null;
    if (!openForm) waiting.go();
  }, [openForm]);
  // Where to go once the Save pressed on the leave sheet has finished.
  const [afterSave, setAfterSave] = useState<{ go: () => void } | null>(null);
  const [saveRequest, setSaveRequest] = useState(0);
  // Goes up on Discard: the page starts again, also where it stays mounted.
  const [discardCount, setDiscardCount] = useState(0);
  // A features page brings its own list: the frame shows it in one wide column.
  const featurePage = SHOWN_PAGES.find((page) => page.title === destination);
  // The open features page's draft, as it last reported it.
  const featureDraft = useRef<DraftActions | null>(null);
  // Where to go once a features page's save has ended.
  const featureWaiting = useRef<{ go: () => void } | null>(null);
  // Leaving the assistant page with changes asks first: Save, Discard or Stay.
  // The same holds for Speech, AI providers and the features pages, which tell
  // the frame themselves, and for every other page with a form.
  const tellsItself =
    destination === "Assistants" ||
    destination === "Speech" ||
    destination === "AI providers" ||
    destination === "Appearance" ||
    featurePage !== undefined;
  const hasUnsaved = pageChanged && tellsItself;
  const unsavedForm = tellsItself ? undefined : openForm;
  const leave = (go: () => void, changes?: readonly string[]) =>
    // An open sheet asks first, for itself.
    leaveSheets(() => {
      // A newer way out replaces one that still waits for its save.
      featureWaiting.current = null;
      formWaiting.current = null;
      answerWaiting.current = null;
      if (hasUnsaved) setAsking({ go, changes });
      else if (unsavedForm) setAsking({ go, form: unsavedForm });
      else go();
    });
  const mustAsk = () =>
    hasUnsaved || unsavedForm !== undefined || sheetsHoldInput();
  useAskBeforeUnload(mustAsk);
  // Speech and AI providers report no "saved": their page is clean again when
  // the Save pressed on the leave sheet has finished.
  useEffect(() => {
    if (afterSave && !pageChanged && destination !== "Assistants") {
      afterSave.go();
      setAfterSave(null);
    }
  }, [afterSave, pageChanged, destination]);
  const assistantOpen = assistants.adding || assistants.chosen !== undefined;
  // The built panel talks to the real server; the dev mock runs on the fake.
  const features = useMemo(
    () =>
      onServer
        ? createServerFeaturesInterface(bridge)
        : createFakeFeaturesInterface(),
    [bridge, onServer],
  );
  // A device may have asked to join since the list was read: read it again
  // each time the Devices destination opens.
  const { reload: reloadDevices } = devicesState;
  useEffect(() => {
    if (destination === "Devices") reloadDevices();
  }, [destination, reloadDevices]);
  const waitingChosen = devicesState.waiting.find(
    (one) => one.device === devicesState.chosen,
  );
  // A device that was approved, rejected or removed leaves its page.
  const leaveDevice = () => {
    devicesState.setChosen(undefined);
    devicesState.reload();
    setLevel("list");
    setDeep(false);
  };
  const logsView = LOGS_VIEWS[destination];
  // A member's own page, a destination without a list of items, a log and a
  // features page (it brings its own list) have two columns.
  const noList =
    memberPage(destination) ||
    destination === ABOUT_YOU ||
    destination === HELP_DESTINATION.name ||
    destination === "AI providers" ||
    destination === "Speech" ||
    destination === "Appearance" ||
    destination === "Vault" ||
    destination === "AI tools" ||
    destination === "About" ||
    logsView !== undefined ||
    featurePage !== undefined;
  // With two columns the third level (an item) turns the side bar into a rail.
  const [deep, setDeep] = useState(true);
  const rail =
    narrow &&
    deep &&
    ((destination === "People" && hasPerson) ||
      (destination === "Devices" && devicesState.chosen !== undefined) ||
      (destination === "Assistants" && assistantOpen));
  // With no list column, the page takes the place of the list.
  const shownLevel = noList && level === "list" ? "page" : level;
  const showDestinations = phone ? shownLevel === "destinations" : true;
  const showList = !noList && (phone ? shownLevel === "list" : true);
  const showPage = phone ? shownLevel === "page" : noList || !narrow || rail;
  // What is shown has an address of its own, with what is open on the page.
  let openItem = item;
  if (destination === "People") openItem = personId;
  else if (destination === "Devices") openItem = devicesState.chosen;
  else if (destination === "Assistants") {
    openItem = assistants.adding ? NEW_ITEM : assistants.chosenId;
  }
  let place: Place | undefined;
  if (showDestinations && phone) place = { page: MENU_PAGE };
  // Until the people are known, whose page shows is not.
  else if (destination !== "People" || known) {
    place = {
      page: pagePart(destination),
      item: showPage ? openItem : undefined,
    };
  }
  useAddress({
    shown: place,
    mustAsk,
    ask: leave,
    goTo: (asked) => {
      // One with nothing typed in it did not ask.
      setSheet(undefined);
      setReporting(false);
      if (asked?.page === MENU_PAGE) {
        setLevel("destinations");
        return;
      }
      const name = destinationAt(asked);
      const asksFor = name && asked?.item;
      setDestination(name ?? landing);
      setItem(asksFor);
      setLevel(
        asksFor !== undefined || memberPage(name ?? landing) ? "page" : "list",
      );
      setDeep(asksFor !== undefined);
      if (name === "Devices") devicesState.setChosen(asksFor);
      if (name === "Assistants") {
        assistants.setAdding(asksFor === NEW_ITEM);
        assistants.setChosenId(asksFor === NEW_ITEM ? undefined : asksFor);
      }
      if (name === "People" && asksFor !== undefined) {
        setChosen(asksFor);
        setMockChosen(mockPeople.find((one) => one.id === asksFor)?.email);
      }
    },
  });
  // Kept with the sign-in too, for a tab that opens the server's own address.
  const location = place && pathOf(place).slice(1);
  useEffect(() => {
    if (location !== undefined) keepPageLocation(bridge, location);
  }, [bridge, location]);
  // The wait line is at the top of the page column. A phone has one column at
  // a time, and a narrow window may show no page: there it is over them all.
  const lineOverFrame = phone || !showPage;
  let columns = "grid-cols-[15rem_18rem_1fr]";
  if (phone) columns = "grid-cols-1";
  else if (noList) columns = "grid-cols-[15rem_1fr]";
  else if (rail) columns = "grid-cols-[4rem_14rem_1fr]";
  else if (narrow || noList) columns = "grid-cols-[15rem_1fr]";

  const leaveSheet = asking ? (
    <LeaveSheetLayer
      changes={
        asking.changes ?? [
          asking.form?.name ??
            WHAT_CHANGED[destination] ??
            featurePage?.title ??
            destination,
        ]
      }
      saveLabel={asking.form?.saveLabel}
      onSave={() => {
        setAsking(null);
        if (asking.form) {
          const waiting = { go: asking.go, wasSaving: false };
          formWaiting.current = waiting;
          const answer = asking.form.save();
          if (!answer) return;
          // This form says itself how it went. Refused: the page stays, with
          // the reason on it.
          formWaiting.current = null;
          answerWaiting.current = waiting;
          void answer.then((went) => {
            if (went && answerWaiting.current === waiting) waiting.go();
          });
        } else if (featurePage) {
          // Only the save's result goes on. When it failed, or an edit
          // is left, the page stays.
          featureWaiting.current = asking;
          void featureDraft.current?.saveToLeave().then((clean) => {
            if (clean && featureWaiting.current === asking) asking.go();
          });
        } else {
          setAfterSave(asking);
          setSaveRequest((now) => now + 1);
        }
      }}
      onDiscard={() => {
        setAsking(null);
        if (featurePage) {
          // The page may stay mounted (a phone's Back), so drop the draft. A
          // save that still runs ends first: its answer changes what is saved.
          featureWaiting.current = asking;
          const draft = featureDraft.current;
          void draft?.saveSettled().then(() => {
            if (featureWaiting.current !== asking) return;
            draft.discard();
            setPageChanged(false);
            asking.go();
          });
        } else {
          setPageChanged(false);
          // First, because the page that starts again reads what is kept
          // before the old one is gone.
          forgetTyped(
            ASSISTANT_FORMS,
            AI_PROVIDERS_FORM,
            SPEECH_FORM,
            APPEARANCE_FORM,
            ...(asking.form ? ["panel/"] : []),
          );
          setDiscardCount((now) => now + 1);
          asking.go();
        }
      }}
      onStay={() => setAsking(null)}
    />
  ) : null;

  return (
    // As high as the screen, with one row that never grows past it: each column
    // scrolls inside itself. `contain:layout` keeps the sheets, which are
    // `fixed`, inside the frame, so also above the keyboard.
    <Backdrop
      className={`relative top-[var(--screen-top)] grid h-[var(--screen-h)] grid-rows-[minmax(0,1fr)] gap-3 pt-[max(var(--s-3),var(--safe-top))] pr-[max(var(--s-3),var(--safe-right))] pb-[max(var(--s-3),var(--safe-bottom))] pl-[max(var(--s-3),var(--safe-left))] [contain:layout] ${columns}`}
    >
      {rail ? (
        <Glass className="flex flex-col items-center gap-3 overflow-y-auto p-3">
          {destinations.map((one) => (
            <RoundButton
              key={one.name}
              size="small"
              aria-label={one.name}
              title={one.name}
              on={one.name === destination}
              icon={<Icon icon={one.icon} />}
              onClick={() =>
                leave(() => {
                  openDestination(one.name);
                  setLevel("list");
                  setDeep(false);
                })
              }
            />
          ))}
          <RoundButton
            size="small"
            aria-label={WEB_APP_WORDS}
            title={WEB_APP_WORDS}
            className="mt-auto"
            icon={<Icon icon={Browser} />}
            onClick={openWebApp}
          />
          <RoundButton
            size="small"
            aria-label={REPORT_WORDS}
            title={REPORT_WORDS}
            icon={<Icon icon={Bug} />}
            onClick={() => setReporting(true)}
          />
          {signOutControl ? (
            <RoundButton
              size="small"
              aria-label="Sign out"
              title="Sign out"
              disabled={signingOut}
              icon={<Icon icon={SignOutIcon} />}
              onClick={signOutControl}
            />
          ) : null}
          <VersionLine {...version} form="rail" />
        </Glass>
      ) : showDestinations ? (
        // Only the list scrolls: the buttons at the foot stay in sight.
        <Glass className="flex min-h-[0] flex-col gap-3 p-3">
          <Search
            aria-label="Search settings"
            placeholder="Search"
            className="flex-none"
          />
          <List
            kind="inset"
            className="min-h-[0] flex-1 overflow-y-auto p-0 [&>*]:shrink-0"
          >
            {destinations.map((one) => (
              <Row
                key={one.name}
                leading={<Icon icon={one.icon} />}
                title={one.name}
                selected={one.name === destination}
                onClick={() => {
                  if (!phone && one.name === destination && innerBack.current) {
                    innerBack.current();
                    return;
                  }
                  leave(() => {
                    openDestination(one.name);
                    setLevel(memberPage(one.name) ? "page" : "list");
                    setDeep(false);
                  });
                }}
              />
            ))}
          </List>
          {signOutBanner}
          <Button
            icon={<Browser />}
            className="flex-none self-start"
            onClick={openWebApp}
          >
            {WEB_APP_WORDS}
          </Button>
          <Button
            icon={<Bug />}
            className="flex-none self-start"
            onClick={() => setReporting(true)}
          >
            {REPORT_WORDS}
          </Button>
          {signOutControl ? (
            <Button
              kind="quiet"
              icon={<SignOutIcon />}
              className="flex-none self-start"
              disabled={signingOut}
              onClick={signOutControl}
            >
              Sign out
            </Button>
          ) : null}
          <VersionLine {...version} />
        </Glass>
      ) : null}
      <div
        className={`min-h-[0] min-w-0 flex-col gap-3 overflow-y-auto py-3 ${showList ? "flex" : "hidden"}`}
      >
        {phone ? (
          <BackLink
            className="self-start px-3"
            onClick={() => leave(() => setLevel("destinations"))}
          >
            Back
          </BackLink>
        ) : null}
        {rail ? signOutBanner : null}
        <h2 className="type-heading px-3">{destination}</h2>
        {destination === "People" && onServer ? (
          <>
            {peopleState.problem ? (
              <Banner kind="error">{peopleState.problem}</Banner>
            ) : null}
            <PeopleList
              people={people}
              removed={removed}
              photos={peopleState.photos}
              chosen={chosen}
              onChoose={(id) =>
                leave(() => {
                  setChosen(id);
                  setLevel("page");
                  setDeep(true);
                })
              }
              onInvite={() => setSheet("person")}
            />
          </>
        ) : destination === "People" ? (
          <>
            <List className="flex-1">
              {mockPeople.map((one) => (
                <Row
                  key={one.email}
                  leading={<Avatar name={one.name} />}
                  title={one.name}
                  description={one.email}
                  selected={one.email === mockChosen}
                  onClick={() => {
                    setMockChosen(one.email);
                    setLevel("page");
                    setDeep(true);
                  }}
                />
              ))}
            </List>
            <Button kind="quiet" icon={<Plus />} className="self-start">
              Invite a person
            </Button>
          </>
        ) : destination === "Assistants" ? (
          <AssistantsList
            assistants={assistants.assistants}
            providers={assistants.providers}
            chosenId={
              assistants.adding ? undefined : assistants.chosen?.assistantId
            }
            onChoose={(assistantId) =>
              leave(() => {
                assistants.setAdding(false);
                assistants.setChosenId(assistantId);
                setLevel("page");
                setDeep(true);
              })
            }
            onAdd={() =>
              leave(() => {
                assistants.setAdding(true);
                setLevel("page");
                setDeep(true);
              })
            }
          />
        ) : destination === "Devices" ? (
          <>
            {devicesState.problem ? (
              <Banner kind="error">{devicesState.problem}</Banner>
            ) : null}
            <DevicesList
              member={member}
              devices={devicesState.devices}
              waiting={devicesState.waiting}
              invites={devicesState.invites}
              notSignedIn={devicesState.notSignedIn}
              chosenId={devicesState.chosen}
              onChoose={(id) =>
                leave(() => {
                  devicesState.setChosen(id);
                  setLevel("page");
                  setDeep(true);
                })
              }
              onInvite={() => setSheet("device")}
              onWithdraw={devicesState.withdraw}
            />
          </>
        ) : (
          <p className="type-body px-3 text-text-2">{shown?.summary}</p>
        )}
      </div>
      {/* The page scrolls inside this box, so the leave sheet over it does not. */}
      <div
        className={`relative min-h-[0] min-w-[0] flex-col ${showPage ? "flex" : "hidden"}`}
      >
        {lineOverFrame ? null : <AdminWaitLine bridge={bridge} />}
        <UnsavedForms value={tellOfForm}>
          <PageScroll key={refreshCount}>
            {phone ? (
              <BackLink
                className="self-start"
                onClick={() => {
                  if (innerBack.current) innerBack.current();
                  else {
                    leave(() => {
                      setLevel(noList ? "destinations" : "list");
                      setDeep(false);
                    });
                  }
                }}
              >
                Back
              </BackLink>
            ) : null}
            {memberPage(destination) ? (
              opened.person ? (
                <MemberPage
                  key={discardCount}
                  bridge={bridge}
                  person={opened.person}
                  destination={destination}
                />
              ) : null
            ) : destination === ABOUT_YOU ? (
              <AboutYouPage key={discardCount} api={aboutYouApi} />
            ) : destination === HELP_DESTINATION.name ? (
              <HelpPage
                role={member ? "member" : "admin"}
                onOpenPage={(name) => {
                  openDestination(name);
                  setLevel(memberPage(name) ? "page" : "list");
                  setDeep(false);
                }}
              />
            ) : destination === "Vault" ? (
              <VaultPage api={vaultApi} />
            ) : destination === "AI tools" ? (
              <VendorToolsPage key={discardCount} api={vendorToolsApi} />
            ) : destination === "About" ? (
              <Suspense fallback={null}>
                <AboutPage />
              </Suspense>
            ) : logsView ? (
              <LogsPage
                api={logsApi}
                view={logsView}
                item={item}
                onItemChange={setItem}
              />
            ) : featurePage ? (
              <featurePage.Page
                features={features}
                item={item}
                onItemChange={setItem}
                innerBack={innerBack}
                askToLeave={leave}
                // The page asks first, with `askToLeave`.
                onOpenAiProviders={() => {
                  openDestination("AI providers");
                  setLevel("list");
                  setDeep(false);
                }}
                onUnsavedChanges={(changeCount, actions) => {
                  featureDraft.current = actions;
                  setPageChanged(changeCount > 0);
                }}
              />
            ) : destination === "Appearance" ? (
              <HouseholdAppearancePage
                key={discardCount}
                api={householdAccentApi}
                onChangedChange={setPageChanged}
                saveRequest={saveRequest}
                onSaveFailed={() => setAfterSave(null)}
              />
            ) : destination === "AI providers" ? (
              <AiProvidersPage
                key={discardCount}
                aiProvidersApi={assistants.apis.aiProvidersApi}
                speechApi={assistants.apis.speechApi}
                onChangedChange={setPageChanged}
                saveRequest={saveRequest}
              />
            ) : destination === "Speech" ? (
              <SpeechPage
                key={discardCount}
                speechApi={assistants.apis.speechApi}
                bridge={member ? undefined : bridge}
                onChangedChange={setPageChanged}
                saveRequest={saveRequest}
                onSaveFailed={() => setAfterSave(null)}
              />
            ) : destination === "Assistants" && assistantOpen ? (
              <AssistantPage
                key={discardCount}
                {...assistants.apis}
                member={member}
                assistant={
                  assistants.adding ? null : (assistants.chosen ?? null)
                }
                onChangedChange={setPageChanged}
                saveRequest={saveRequest}
                onSaved={(kept) => {
                  if (afterSave) {
                    setPageChanged(false);
                    afterSave.go();
                    setAfterSave(null);
                  } else {
                    assistants.setAdding(false);
                    assistants.setChosenId(kept.assistantId);
                  }
                  assistants.reload().catch(() => {});
                }}
                onDiscarded={() => assistants.setAdding(false)}
                onRemoved={(removedId) => {
                  assistants.setChosenId((now) =>
                    now === removedId ? undefined : now,
                  );
                  assistants.reload().catch(() => {});
                }}
              />
            ) : destination === "People" && onServer && person ? (
              <PersonPage
                key={`${person.id} ${discardCount}`}
                api={peopleApi}
                person={person.id}
                photo={peopleState.photos[person.id]}
                onChanged={peopleState.reload}
                onPhotoUploaded={peopleState.refreshPhoto}
                ownGroup={
                  person.id === opened.person ? (
                    <GoogleAccountsGroup bridge={bridge} />
                  ) : undefined
                }
              />
            ) : destination === "People" && mockPerson ? (
              <>
                <Path parts={["People", mockPerson.name]} />
                <h1 className="type-title">{mockPerson.name}</h1>
                <List kind="inset">
                  <Row title="Email" description={mockPerson.email} />
                  <Row title="Role" description={mockPerson.role} />
                  {mockPerson.assistantName ? (
                    <Row
                      title="Default assistant"
                      description={mockPerson.assistantName}
                    />
                  ) : null}
                </List>
              </>
            ) : destination === "Devices" && waitingChosen ? (
              <WaitingDevicePage
                key={waitingChosen.device}
                api={devicesApi}
                waiting={waitingChosen}
                onDecided={leaveDevice}
              />
            ) : destination === "Devices" && devicesState.chosen ? (
              <DevicePage
                key={`${devicesState.chosen} ${discardCount}`}
                api={devicesApi}
                device={devicesState.chosen}
                member={member}
                viewer={opened.person}
                connected={
                  devicesState.devices.find(
                    (one) => one.device === devicesState.chosen,
                  )?.connected
                }
                onChanged={devicesState.reload}
                onRemoved={leaveDevice}
              />
            ) : (
              <p className="type-body text-text-2">
                {destination === "People"
                  ? "Choose a person to see their page."
                  : destination === "Devices"
                    ? "Choose a device to see its page."
                    : (shown?.summary ?? "")}
              </p>
            )}
          </PageScroll>
        </UnsavedForms>
        {showPage ? leaveSheet : null}
      </div>
      {/* A changed page that is hidden (a phone's list) cannot show the sheet. */}
      {leaveSheet && !showPage ? (
        <div className="fixed inset-[0px] z-[10]">{leaveSheet}</div>
      ) : null}
      {lineOverFrame ? (
        <AdminWaitLine bridge={bridge} className="mt-[var(--safe-top)]" />
      ) : null}
      <OtherPersonLink bridge={bridge} device={opened.device} leave={leave} />
      {reporting ? (
        <ReportSheet
          fileReport={fileReport}
          onClose={() => setReporting(false)}
        />
      ) : null}
      {sheet === "person" ? (
        <InviteSheet
          api={peopleApi}
          onClose={() => setSheet(undefined)}
          onInvited={peopleState.reload}
        />
      ) : null}
      {sheet === "device" ? (
        <HouseholdInviteSheet
          api={devicesApi}
          onClose={() => setSheet(undefined)}
          onMade={devicesState.reload}
        />
      ) : null}
    </Backdrop>
  );
}

import {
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
import { AdminWaitLine, useRefreshCount } from "@heem/screens";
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
  Path,
  RoundButton,
  Row,
  Search,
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
import { onOpenedLink, openedLink } from "../openedLink";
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
  destinationsFor,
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
import { forgetTyped, keptFormAfter, keptTyped } from "../typed/keptTyped";
import {
  createMemberAiProvidersApi,
  createMemberSpeechApi,
} from "./memberApis";
import { PageScroll } from "./PageSaveBar";
import { PHONE_QUERY, useMedia } from "./useMedia";
import { useShownAccent } from "./useShownAccent";

// About is its own chunk: the licence list is large and is read only there.
const AboutPage = lazy(() =>
  import("../pages/about").then((page) => ({ default: page.AboutPage })),
);

const DESTINATIONS = [
  { name: "People", icon: Users, summary: "The people of your household." },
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
  { name: "About", icon: Info, summary: "Licences of everything in Heem." },
];

const REPORT_WORDS = "Report a bug or idea";

const LOGS_VIEWS: Record<string, LogsView | undefined> = {
  Summoning: "summoning",
  Requests: "requests",
  "Admin access": "access",
  Audit: "audit",
};

const NARROW_QUERY = "(min-width: 600px) and (max-width: 1000px)";

/** The assistants of the list column and which one the page shows. */
function useAssistants(
  shown: boolean,
  bridge: Bridge,
  member: boolean,
  ownPerson: string | undefined,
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
  const [chosenId, setChosenId] = useState<string | undefined>(
    unsaved === NEW_ASSISTANT ? undefined : unsaved,
  );
  const [adding, setAdding] = useState(unsaved === NEW_ASSISTANT);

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
  const [peopleApi] = useState(() =>
    createPeopleApi(bridge, { credential: keptCredential }),
  );
  const [devicesApi] = useState(() => createDevicesApi(bridge));
  const member = opened.role === "member";
  useShownAccent(bridge, opened.person, member);
  // Only an admin on the real server asks for the people and devices.
  const peopleState = usePeople(peopleApi, onServer && !member);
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
  // A member gets only their own destinations; the server still judges every
  // request and leaves out what is not theirs. Profile and Settings have no
  // list column.
  const memberPage = (name: string) =>
    member && (name === PROFILE || name === OWN_SETTINGS);
  const destinations = destinationsFor(
    member ? "member" : "admin",
    DESTINATIONS,
  );
  // After a reload the page with unsaved changes, or the features page that was
  // open, else the landing place.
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
  const [destination, setDestination] = useState(
    () =>
      unsavedDestination ??
      (member
        ? undefined
        : SHOWN_PAGES.find((page) => page.name === opened.featureName)
            ?.title) ??
      landingFor(member ? "member" : "admin"),
  );
  // While the Devices destination is open, the waiting list is read again
  // every few seconds. A member reads only the devices list.
  const devicesState = useDevices(
    devicesApi,
    onServer && (!member || destination === "Devices"),
    destination === "Devices",
    member,
    unsavedDevice,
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
  // the person page that was open before a reload.
  const [level, setLevel] = useState<"destinations" | "list" | "page">(
    opened.personId === undefined && !member && !unsavedDestination
      ? "list"
      : "page",
  );
  // The way back inside a features page that shows its own second level.
  const innerBack = useRef<(() => void) | null>(null);
  const mockPerson = mockPeople.find((one) => one.email === mockChosen);
  const { people, removed, chosen, setChosen } = peopleState;
  const person = [...people, ...removed].find((one) => one.id === chosen);

  // Kept for a reload, once the people are known: "people/<person id>" while
  // the person's page is visible and the server gave ids, else "people". On a
  // phone the page is visible only at the page level. Before the people are
  // known the stored place is not overwritten.
  const personId = onServer ? person?.id : mockPerson?.id;
  const hasPerson = onServer ? person !== undefined : mockPerson !== undefined;
  const known = onServer ? people.length > 0 : mockPeople.length > 0;
  const detailVisible = !phone || level === "page";
  useEffect(() => {
    if (destination !== "People" || !known) return;
    keepPageLocation(
      bridge,
      personId === undefined || !detailVisible
        ? "people"
        : `people/${personId}`,
    );
  }, [bridge, destination, known, personId, detailVisible]);

  // A features page is kept as "features/<page key>". Another destination
  // without a kept place of its own yet clears it back to "people", so a
  // reload does not return to a features page left earlier.
  const keptFeature = SHOWN_PAGES.find(
    (page) => page.title === destination,
  )?.name;
  useEffect(() => {
    if (destination === "People" || member) return;
    keepPageLocation(
      bridge,
      keptFeature === undefined ? "people" : `features/${keptFeature}`,
    );
  }, [bridge, destination, keptFeature, member]);

  // After a reload the person of the stored page is chosen, once the people
  // are known; one that is gone leaves the first person chosen.
  const restored = useRef(false);
  useEffect(() => {
    if (restored.current || people.length === 0) return;
    restored.current = true;
    if (people.some((one) => one.id === opened.personId)) {
      setChosen(opened.personId);
    }
  }, [people, opened.personId, setChosen]);

  // Only a signed-in browser of the real server has a device to remove.
  const signOutControl =
    onServer && opened.device !== undefined
      ? () => {
          setSigningOut(true);
          setSignOutProblem("");
          signOut(bridge, opened.device as string).then(
            () => {
              forgetTyped("");
              window.location.reload();
            },
            (error: Error) => {
              setSigningOut(false);
              setSignOutProblem(error.message);
            },
          );
        }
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
  );
  // Whether the assistant page shows unsaved changes (decision 296).
  const [pageChanged, setPageChanged] = useState(false);
  // Where the admin wanted to go, held while the leave sheet asks first.
  const [asking, setAsking] = useState<{
    go: () => void;
    /** What changed, when the page itself says it. */
    changes?: readonly string[];
  } | null>(null);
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
  // The same holds for Speech, AI providers and the features pages.
  const leave = (go: () => void, changes?: readonly string[]) => {
    const hasSave =
      destination === "Assistants" ||
      destination === "Speech" ||
      destination === "AI providers" ||
      destination === "Appearance" ||
      featurePage !== undefined;
    // A newer way out replaces one that still waits for its save.
    featureWaiting.current = null;
    if (hasSave && pageChanged) setAsking({ go, changes });
    else go();
  };
  // A link that opens in this tab asks for a page: as if it was pressed in the
  // side bar, so unsaved changes ask first.
  const openAskedPage = () => {
    const title = SHOWN_PAGES.find(
      (page) => `features/${page.name}` === openedLink.page,
    )?.title;
    if (title === undefined || !destinations.some((one) => one.name === title))
      return;
    if (title === destination) {
      setLevel("page");
      return;
    }
    leave(() => {
      setDestination(title);
      setLevel("list");
      setDeep(false);
    });
  };
  const openAsked = useRef(openAskedPage);
  openAsked.current = openAskedPage;
  useEffect(() => onOpenedLink(() => openAsked.current()), []);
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
          destination === "Speech"
            ? "Speech settings"
            : destination === "AI providers"
              ? "This provider"
              : destination === "Appearance"
                ? "Household accent"
                : (featurePage?.title ?? "This assistant"),
        ]
      }
      onSave={() => {
        setAsking(null);
        if (featurePage) {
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
                  setDestination(one.name);
                  setLevel("list");
                  setDeep(false);
                })
              }
            />
          ))}
          <RoundButton
            size="small"
            aria-label={REPORT_WORDS}
            title={REPORT_WORDS}
            className="mt-auto"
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
                    setDestination(one.name);
                    setLevel(memberPage(one.name) ? "page" : "list");
                    setDeep(false);
                  });
                }}
              />
            ))}
          </List>
          {signOutBanner}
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
              onChoose={(id) => {
                setChosen(id);
                setLevel("page");
                setDeep(true);
              }}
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
              chosenId={devicesState.chosen}
              onChoose={(id) => {
                devicesState.setChosen(id);
                setLevel("page");
                setDeep(true);
              }}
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
                bridge={bridge}
                person={opened.person}
                destination={destination}
              />
            ) : null
          ) : destination === "Vault" ? (
            <VaultPage api={vaultApi} />
          ) : destination === "AI tools" ? (
            <VendorToolsPage api={vendorToolsApi} />
          ) : destination === "About" ? (
            <Suspense fallback={null}>
              <AboutPage />
            </Suspense>
          ) : logsView ? (
            <LogsPage api={logsApi} view={logsView} />
          ) : featurePage ? (
            <featurePage.Page
              features={features}
              innerBack={innerBack}
              askToLeave={leave}
              // The page asks first, with `askToLeave`.
              onOpenAiProviders={() => {
                setDestination("AI providers");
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
              assistant={assistants.adding ? null : (assistants.chosen ?? null)}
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
              key={person.id}
              api={peopleApi}
              person={person.id}
              photo={peopleState.photos[person.id]}
              onChanged={peopleState.reload}
              onPhotoUploaded={peopleState.refreshPhoto}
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
              key={devicesState.chosen}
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
        {showPage ? leaveSheet : null}
      </div>
      {/* A changed page that is hidden (a phone's list) cannot show the sheet. */}
      {leaveSheet && !showPage ? (
        <div className="fixed inset-[0px] z-[10]">{leaveSheet}</div>
      ) : null}
      {lineOverFrame ? (
        <AdminWaitLine bridge={bridge} className="mt-[var(--safe-top)]" />
      ) : null}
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

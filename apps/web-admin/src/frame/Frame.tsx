import {
  Cpu,
  Desktop,
  Ear,
  Key,
  ListMagnifyingGlass,
  Microphone,
  Plus,
  Receipt,
  Robot,
  ShieldCheck,
  SignOut as SignOutIcon,
  Users,
} from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  Avatar,
  Backdrop,
  BackLink,
  Banner,
  Button,
  Glass,
  Icon,
  List,
  Path,
  RoundButton,
  Row,
  Search,
} from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import {
  createFakeFeaturesInterface,
  createServerFeaturesInterface,
  SHOWN_PAGES,
} from "../pages/features";
import {
  createFakeLogsApi,
  createServerLogsApi,
  LogsPage,
  type LogsView,
} from "../pages/logs";
import { destinationsFor, landingFor } from "../pages/member/destinations";
import { MemberPage } from "../pages/member/MemberPage";
import {
  createFakeVaultApi,
  createServerVaultApi,
  VaultPage,
} from "../pages/vault";
import {
  keepPageLocation,
  listPeopleOnServer,
  type Opened,
  type Person,
  peopleOf,
  signOut,
} from "../setup/firstRun";

const DESTINATIONS = [
  { name: "People", icon: Users, summary: "The people of your household." },
  { name: "Assistants", icon: Robot, summary: "The assistants you made." },
  { name: "Devices", icon: Desktop, summary: "The devices signed in." },
  {
    name: "AI providers",
    icon: Cpu,
    summary: "What the assistants think with.",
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
];

const LOGS_VIEWS: Record<string, LogsView | undefined> = {
  Summoning: "summoning",
  Requests: "requests",
  "Admin access": "access",
  Audit: "audit",
};

const PHONE_QUERY = "(max-width: 599px)";
const NARROW_QUERY = "(min-width: 600px) and (max-width: 1000px)";

/** True while the media query matches. */
function useMedia(queryText: string) {
  const [matches, setMatches] = useState(
    () => window.matchMedia(queryText).matches,
  );
  useEffect(() => {
    const query = window.matchMedia(queryText);
    const update = () => setMatches(query.matches);
    update();
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, [queryText]);
  return matches;
}

/** The admin panel: three columns, "Three columns, calmer". Only People has content. */
export function Frame(props: { bridge: Bridge; opened: Opened }) {
  const { bridge, opened } = props;
  const onServer = !import.meta.env.DEV;
  const [people, setPeople] = useState<Person[]>(() =>
    import.meta.env.DEV && opened.household ? peopleOf(opened.household) : [],
  );
  const [vaultApi] = useState(() =>
    onServer
      ? createServerVaultApi(bridge)
      : createFakeVaultApi(["openrouter_api_key"]),
  );
  const [logsApi] = useState(() =>
    onServer ? createServerLogsApi(bridge) : createFakeLogsApi(),
  );
  const [signingOut, setSigningOut] = useState(false);
  const [peopleProblem, setPeopleProblem] = useState("");
  const [signOutProblem, setSignOutProblem] = useState("");
  const phone = useMedia(PHONE_QUERY);
  const narrow = useMedia(NARROW_QUERY);
  // A member gets only their own destinations, with no list column; the
  // server still judges every request.
  const member = opened.role === "member";
  const destinations = destinationsFor(
    member ? "member" : "admin",
    DESTINATIONS,
  );
  // After a reload the features page that was open, else the landing place.
  const [destination, setDestination] = useState(
    () =>
      (member
        ? undefined
        : SHOWN_PAGES.find((page) => page.name === opened.featureName)
            ?.title) ?? landingFor(member ? "member" : "admin"),
  );
  // The first admin is chosen on arrival.
  const [chosen, setChosen] = useState<string | undefined>(people[0]?.email);
  // On a phone one level shows at a time. Arrival shows the People list, or
  // the person page that was open before a reload.
  const [level, setLevel] = useState<"destinations" | "list" | "page">(
    opened.personId === undefined && !member ? "list" : "page",
  );
  const listLevel = member ? "page" : "list";
  const person = people.find((one) => one.email === chosen);

  // Kept for a reload, once the people are known: "people/<person id>" while
  // the person's page is visible and the server gave ids, else "people". On a
  // phone the page is visible only at the page level. Before the people are
  // known the stored place is not overwritten.
  const personId = person?.id;
  const known = people.length > 0;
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

  // The built panel asks the real server for the people; the dev mock keeps
  // what the set-up learned.
  // A person of the stored page that is gone falls back to the first one.
  useEffect(() => {
    if (!onServer || member) return;
    let current = true;
    listPeopleOnServer(bridge)
      .then((listed) => {
        if (!current) return;
        setPeople(listed);
        setChosen(
          (now) =>
            now ??
            listed.find((one) => one.id === opened.personId)?.email ??
            listed[0]?.email,
        );
      })
      .catch((error: Error) => current && setPeopleProblem(error.message));
    return () => {
      current = false;
    };
  }, [bridge, onServer, member, opened.personId]);

  // Only a signed-in browser of the real server has a device to remove.
  const signOutControl =
    onServer && opened.device !== undefined
      ? () => {
          setSigningOut(true);
          setSignOutProblem("");
          signOut(bridge, opened.device as string).then(
            () => window.location.reload(),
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
  // The built panel talks to the real server; the dev mock runs on the fake.
  const features = useMemo(
    () =>
      onServer
        ? createServerFeaturesInterface(bridge)
        : createFakeFeaturesInterface(),
    [bridge, onServer],
  );
  // A features page brings its own list: the frame shows it in one wide column.
  const featurePage = member
    ? undefined
    : SHOWN_PAGES.find((page) => page.title === destination);
  // With two columns the third level (a person) turns the side bar into a rail.
  const [deep, setDeep] = useState(true);
  const rail =
    narrow && deep && destination === "People" && person !== undefined;
  // A member, the vault, a log and a features page have no list column (a
  // features page brings its own list): the page takes its place.
  const logsView = LOGS_VIEWS[destination];
  const noList =
    member ||
    destination === "Vault" ||
    logsView !== undefined ||
    featurePage !== undefined;
  const shownLevel = noList && level === "list" ? "page" : level;
  const showDestinations = phone ? shownLevel === "destinations" : true;
  const showList = !noList && (phone ? shownLevel === "list" : true);
  const showPage = phone ? shownLevel === "page" : noList || !narrow || rail;
  let columns = "grid-cols-[15rem_18rem_1fr]";
  if (phone) columns = "grid-cols-1";
  else if (noList) columns = "grid-cols-[15rem_1fr]";
  else if (rail) columns = "grid-cols-[4rem_14rem_1fr]";
  else if (narrow || noList) columns = "grid-cols-[15rem_1fr]";

  return (
    <Backdrop className={`grid h-screen gap-3 p-3 ${columns}`}>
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
              onClick={() => {
                setDestination(one.name);
                setLevel("list");
                setDeep(false);
              }}
            />
          ))}
          {signOutControl ? (
            <RoundButton
              size="small"
              aria-label="Sign out"
              title="Sign out"
              className="mt-auto"
              disabled={signingOut}
              icon={<Icon icon={SignOutIcon} />}
              onClick={signOutControl}
            />
          ) : null}
        </Glass>
      ) : showDestinations ? (
        <Glass className="flex flex-col gap-3 overflow-y-auto p-3">
          <Search aria-label="Search settings" placeholder="Search" />
          <List kind="inset" className="p-0">
            {destinations.map((one) => (
              <Row
                key={one.name}
                leading={<Icon icon={one.icon} />}
                title={one.name}
                selected={one.name === destination}
                onClick={() => {
                  setDestination(one.name);
                  setLevel(listLevel);
                  setDeep(false);
                }}
              />
            ))}
          </List>
          {signOutBanner}
          {signOutControl ? (
            <Button
              kind="quiet"
              icon={<SignOutIcon />}
              className="mt-auto self-start"
              disabled={signingOut}
              onClick={signOutControl}
            >
              Sign out
            </Button>
          ) : null}
        </Glass>
      ) : null}
      <div
        className={`min-w-0 flex-col gap-3 py-3 ${showList ? "flex" : "hidden"}`}
      >
        {phone ? (
          <BackLink
            className="self-start px-3"
            onClick={() => setLevel("destinations")}
          >
            Back
          </BackLink>
        ) : null}
        {rail ? signOutBanner : null}
        <h2 className="type-heading px-3">{destination}</h2>
        {destination === "People" ? (
          <>
            {peopleProblem ? (
              <Banner kind="error">{peopleProblem}</Banner>
            ) : null}
            <List className="flex-1">
              {people.map((one) => (
                <Row
                  key={one.email}
                  leading={<Avatar name={one.name} />}
                  title={one.name}
                  description={one.email}
                  selected={one.email === chosen}
                  onClick={() => {
                    setChosen(one.email);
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
        ) : (
          <p className="type-body px-3 text-text-2">{shown?.summary}</p>
        )}
      </div>
      <main
        className={`min-w-0 flex-col gap-4 p-6 ${showPage ? "flex" : "hidden"}`}
      >
        {phone ? (
          <BackLink
            className="self-start"
            onClick={() => {
              setLevel(noList ? "destinations" : "list");
              setDeep(false);
            }}
          >
            Back
          </BackLink>
        ) : null}
        {member ? (
          opened.person ? (
            <MemberPage
              bridge={bridge}
              person={opened.person}
              destination={destination}
            />
          ) : null
        ) : destination === "Vault" ? (
          <VaultPage api={vaultApi} />
        ) : logsView ? (
          <LogsPage api={logsApi} view={logsView} />
        ) : featurePage ? (
          <featurePage.Page features={features} />
        ) : destination === "People" && person ? (
          <>
            <Path parts={["People", person.name]} />
            <h1 className="type-title">{person.name}</h1>
            <List kind="inset">
              <Row title="Email" description={person.email} />
              <Row title="Role" description={person.role} />
              {person.assistantName ? (
                <Row
                  title="Default assistant"
                  description={person.assistantName}
                />
              ) : null}
            </List>
          </>
        ) : (
          <p className="type-body text-text-2">
            {destination === "People"
              ? "Choose a person to see their page."
              : (shown?.summary ?? "")}
          </p>
        )}
      </main>
    </Backdrop>
  );
}

import {
  Chat,
  Cpu,
  Desktop,
  Microphone,
  Plus,
  Robot,
  SignOut as SignOutIcon,
  Users,
} from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  Avatar,
  Backdrop,
  BackLink,
  Button,
  Glass,
  Icon,
  List,
  Path,
  RoundButton,
  Row,
  Search,
} from "@heem/ui";
import { useEffect, useState } from "react";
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
  { name: "Feedback", icon: Chat, summary: "Tell us what to improve." },
];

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
  const onServer = import.meta.env.VITE_HEEM_SERVER === "1";
  const [people, setPeople] = useState<Person[]>(() =>
    opened.household ? peopleOf(opened.household) : [],
  );
  const [signingOut, setSigningOut] = useState(false);
  const phone = useMedia(PHONE_QUERY);
  const narrow = useMedia(NARROW_QUERY);
  const [destination, setDestination] = useState("People");
  // The first admin is chosen on arrival.
  const [chosen, setChosen] = useState<string | undefined>(people[0]?.email);

  useEffect(() => {
    if (destination === "People") keepPageLocation(bridge, "people");
  }, [bridge, destination]);

  // The real server lists the people; the mock keeps what the set-up learned.
  useEffect(() => {
    if (!onServer) return;
    let current = true;
    listPeopleOnServer(bridge).then((listed) => {
      if (!current) return;
      setPeople(listed);
      setChosen((now) => now ?? listed[0]?.email);
    });
    return () => {
      current = false;
    };
  }, [bridge, onServer]);

  // Only a signed-in browser of the real server has a device to remove.
  const signOutControl =
    onServer && opened.device !== undefined
      ? () => {
          setSigningOut(true);
          signOut(bridge, opened.device as string).then(() =>
            window.location.reload(),
          );
        }
      : undefined;
  // On a phone one level shows at a time. Arrival shows the People list.
  const [level, setLevel] = useState<"destinations" | "list" | "page">("list");
  const person = people.find((one) => one.email === chosen);
  const shown = DESTINATIONS.find((one) => one.name === destination);
  // With two columns the third level (a person) turns the side bar into a rail.
  const [deep, setDeep] = useState(true);
  const rail =
    narrow && deep && destination === "People" && person !== undefined;
  const showDestinations = phone ? level === "destinations" : true;
  const showList = phone ? level === "list" : true;
  const showPage = phone ? level === "page" : !narrow || rail;
  let columns = "grid-cols-[15rem_18rem_1fr]";
  if (phone) columns = "grid-cols-1";
  else if (rail) columns = "grid-cols-[4rem_14rem_1fr]";
  else if (narrow) columns = "grid-cols-[15rem_1fr]";

  return (
    <Backdrop className={`grid h-screen gap-3 p-3 ${columns}`}>
      {rail ? (
        <Glass className="flex flex-col items-center gap-3 overflow-y-auto p-3">
          {DESTINATIONS.map((one) => (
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
            {DESTINATIONS.map((one) => (
              <Row
                key={one.name}
                leading={<Icon icon={one.icon} />}
                title={one.name}
                selected={one.name === destination}
                onClick={() => {
                  setDestination(one.name);
                  setLevel("list");
                  setDeep(false);
                }}
              />
            ))}
          </List>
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
        <h2 className="type-heading px-3">{destination}</h2>
        {destination === "People" ? (
          <>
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
              setLevel("list");
              setDeep(false);
            }}
          >
            Back
          </BackLink>
        ) : null}
        {destination === "People" && person ? (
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

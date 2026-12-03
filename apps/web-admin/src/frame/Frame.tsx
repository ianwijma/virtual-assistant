import {
  Chat,
  Cpu,
  Desktop,
  Microphone,
  Plus,
  Robot,
  Users,
} from "@heem/assets/icons";
import {
  Avatar,
  Backdrop,
  BackLink,
  Button,
  Glass,
  Icon,
  List,
  Path,
  Row,
  Search,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { type Household, peopleOf } from "../setup/firstRun";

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

/** True below 600 px, where the panel is one column. */
function usePhone() {
  const [phone, setPhone] = useState(
    () => window.matchMedia(PHONE_QUERY).matches,
  );
  useEffect(() => {
    const query = window.matchMedia(PHONE_QUERY);
    const update = () => setPhone(query.matches);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);
  return phone;
}

/** The admin panel: three columns, "Three columns, calmer". Only People has content. */
export function Frame(props: { household: Household }) {
  const people = peopleOf(props.household);
  const phone = usePhone();
  const [destination, setDestination] = useState("People");
  // The first admin is chosen on arrival.
  const [chosen, setChosen] = useState<string | undefined>(people[0]?.email);
  // On a phone one level shows at a time. Arrival shows the People list.
  const [level, setLevel] = useState<"destinations" | "list" | "page">("list");
  const person = people.find((one) => one.email === chosen);
  const shown = DESTINATIONS.find((one) => one.name === destination);
  const showDestinations = !phone || level === "destinations";
  const showList = !phone || level === "list";
  const showPage = !phone || level === "page";

  return (
    <Backdrop
      className={`grid h-screen gap-3 p-3 ${phone ? "grid-cols-1" : "grid-cols-[15rem_18rem_1fr]"}`}
    >
      {showDestinations ? (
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
                }}
              />
            ))}
          </List>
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
          <BackLink className="self-start" onClick={() => setLevel("list")}>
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
              <Row
                title="Default assistant"
                description={person.assistantName}
              />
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

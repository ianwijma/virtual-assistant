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
  Button,
  Glass,
  Icon,
  List,
  Path,
  Row,
  Search,
} from "@heem/ui";
import { useState } from "react";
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

/** The admin panel: three columns, "Three columns, calmer". Only People has content. */
export function Frame(props: { household: Household }) {
  const people = peopleOf(props.household);
  const [destination, setDestination] = useState("People");
  // The first admin is chosen on arrival.
  const [chosen, setChosen] = useState<string | undefined>(people[0]?.email);
  const person = people.find((one) => one.email === chosen);
  const shown = DESTINATIONS.find((one) => one.name === destination);

  return (
    <Backdrop className="grid h-screen grid-cols-[15rem_18rem_1fr] gap-3 p-3">
      <Glass className="flex flex-col gap-3 p-3">
        <Search aria-label="Search settings" placeholder="Search" />
        <List kind="inset" className="p-0">
          {DESTINATIONS.map((one) => (
            <Row
              key={one.name}
              leading={<Icon icon={one.icon} />}
              title={one.name}
              selected={one.name === destination}
              onClick={() => setDestination(one.name)}
            />
          ))}
        </List>
      </Glass>
      <div className="flex flex-col gap-3 py-3">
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
                  onClick={() => setChosen(one.email)}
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
      <main className="flex flex-col gap-4 p-6">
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

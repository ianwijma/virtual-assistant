// The designs for sharing a list with a chosen person, drawn with the real
// components, for the owner to choose from. `?board=1` to `4` draws a board with
// its screens side by side; `?design=<key>` draws one phone screen.
// `?scheme=dark` for the dark scheme.

import {
  CaretDown,
  DotsThree,
  HeemIconProvider,
  ListChecks,
  Lock,
  PencilSimple,
  Plus,
  PushPin,
  UsersThree,
  X,
} from "@heem/assets/icons";
import {
  Avatar,
  AvatarStack,
  Banner,
  Button,
  Glass,
  Icon,
  List,
  MenuButton,
  MenuHeading,
  MenuItem,
  MenuSeparator,
  NewRowView,
  NotificationCard,
  PersonAsk,
  ReducedMotionProvider,
  Row,
  Segmented,
  Select,
  Setting,
  Sheet,
  SheetLayer,
  Toggle,
  TopBar,
} from "@heem/ui";
import { type ComponentProps, type ReactNode, useState } from "react";
import { createRoot } from "react-dom/client";
import { AppLayout, screenAreas, useWidthClass } from "../src";
import { NarrowPage } from "../src/layout/NarrowPage";
import "./styles.css";

const params = new URLSearchParams(location.search);
const scheme = params.get("scheme") === "dark" ? "dark" : "light";

type PickerChoice = ComponentProps<typeof PersonAsk>["choices"][number];

const people: PickerChoice[] = [
  { id: "sam", name: "Sam", initial: "S", accentClass: "accent-ember" },
  { id: "jo", name: "Jo", initial: "J", accentClass: "accent-moss" },
  { id: "robin", name: "Robin", initial: "R", accentClass: "accent-tide" },
];

function PersonAvatar({ person }: { person: PickerChoice }) {
  return (
    <Avatar size={24} name={person.name} className={person.accentClass}>
      {person.initial}
    </Avatar>
  );
}

const toggled = (chosen: string[], id: string) =>
  chosen.includes(id)
    ? chosen.filter((entry) => entry !== id)
    : [...chosen, id];

/** The open list "Gift ideas", with room for a line above its items. */
function OpenList({ above }: { above?: ReactNode }) {
  return (
    <NarrowPage
      bar={<TopBar title="Gift ideas" backLabel="Lists" onBack={() => {}} />}
    >
      <div className="flex flex-col gap-3">
        {above}
        <Glass className="overflow-hidden rounded-lg">
          <List kind="plain">
            {["Scarf", "Board game", "Plant", "Book"].map((words) => (
              <Row key={words} title={words} />
            ))}
          </List>
        </Glass>
      </div>
    </NarrowPage>
  );
}

/** A: choose people as large avatars, then press Share. */
function DesignA() {
  const [chosen, setChosen] = useState(["sam"]);
  return (
    <>
      <OpenList />
      <SheetLayer still>
        <Sheet label="Share Gift ideas" onClose={() => {}}>
          <PersonAsk
            title="Share “Gift ideas”"
            icon={<Icon icon={UsersThree} small />}
            choices={people}
            chosenIds={chosen}
            onChosenChange={setChosen}
            several
            actionLabel="Share"
          />
        </Sheet>
      </SheetLayer>
    </>
  );
}

/** B: a switch per person, at work at once, with the whole household last. */
function DesignB() {
  const [chosen, setChosen] = useState(["sam"]);
  return (
    <>
      <OpenList />
      <SheetLayer still>
        <Sheet title="Share “Gift ideas”" onClose={() => {}}>
          <div>
            {people.map((person) => (
              <Setting
                key={person.id}
                className="px-[0]!"
                leading={<PersonAvatar person={person} />}
                title={person.name}
                description={
                  chosen.includes(person.id) ? "Has this list" : undefined
                }
              >
                <Toggle
                  aria-label={`Share with ${person.name}`}
                  checked={chosen.includes(person.id)}
                  onCheckedChange={() => setChosen(toggled(chosen, person.id))}
                />
              </Setting>
            ))}
            <Setting
              className="px-[0]!"
              leading={<Icon icon={UsersThree} />}
              title="Share with the household"
              description="Everyone, also on the shared devices"
            >
              <Toggle aria-label="Share with the household" />
            </Setting>
          </div>
        </Sheet>
      </SheetLayer>
    </>
  );
}

/** C: who has it stands in the list itself; a touch opens a small menu. */
function DesignC() {
  const [chosen, setChosen] = useState(["sam"]);
  const [open, setOpen] = useState(true);
  const having = people.filter((person) => chosen.includes(person.id));
  return (
    <OpenList
      above={
        <div className="relative z-[2] flex items-center gap-3 px-2">
          <AvatarStack>
            {having.map((person) => (
              <PersonAvatar key={person.id} person={person} />
            ))}
          </AvatarStack>
          <span className="type-label min-w-[0] flex-1 text-text-2">
            {having.length === 0
              ? "Only you see it"
              : `Shared with ${having.map((person) => person.name).join(", ")}`}
          </span>
          <MenuButton
            align="end"
            label="Share with"
            open={open}
            onOpenChange={setOpen}
            trigger={(props) => (
              <Button
                kind="quiet"
                size="small"
                icon={<Icon icon={Plus} small />}
                {...props}
              >
                Share
              </Button>
            )}
          >
            <MenuHeading>Share with</MenuHeading>
            {people.map((person) => (
              <MenuItem
                key={person.id}
                icon={<PersonAvatar person={person} />}
                chosen={chosen.includes(person.id)}
                onSelect={() => setChosen(toggled(chosen, person.id))}
              >
                {person.name}
              </MenuItem>
            ))}
            <MenuSeparator />
            <MenuItem icon={<Icon icon={UsersThree} small />}>
              Share with the household
            </MenuItem>
          </MenuButton>
        </div>
      }
    />
  );
}

const accessWords: Record<string, string> = {
  look: "Can look",
  change: "Can change",
};
const accessOptions = ["look", "change"].map((value) => ({
  value,
  label: accessWords[value] ?? "",
}));

/** Design B with the choice "Can look" or "Can change", in three places. */
function AccessDesign({ place }: { place: "under" | "line" | "select" }) {
  const [access, setAccess] = useState<Record<string, string>>({
    sam: "change",
    jo: "look",
  });
  const set = (id: string, value: string) =>
    setAccess({ ...access, [id]: value });
  return (
    <>
      <OpenList />
      <SheetLayer still>
        <Sheet title="Share “Gift ideas”" onClose={() => {}}>
          <div>
            {people.map((person) => {
              const now = access[person.id] ?? "";
              return (
                <div
                  key={person.id}
                  className="[&+&]:border-0 [&+&]:border-t [&+&]:border-solid [&+&]:border-line"
                >
                  <Setting
                    className="px-[0]!"
                    leading={<PersonAvatar person={person} />}
                    title={person.name}
                    description={
                      place === "line" && now ? (
                        <MenuButton
                          label={`What ${person.name} may do`}
                          className="z-[1]"
                          trigger={(props) => (
                            <button
                              type="button"
                              className="type-label flex cursor-pointer items-center gap-1 border-0 bg-transparent p-[0] text-accent-text"
                              {...props}
                            >
                              {accessWords[now]}
                              <Icon icon={CaretDown} small />
                            </button>
                          )}
                        >
                          {accessOptions.map((option) => (
                            <MenuItem
                              key={option.value}
                              chosen={option.value === now}
                              onSelect={() => set(person.id, option.value)}
                            >
                              {option.label}
                            </MenuItem>
                          ))}
                        </MenuButton>
                      ) : undefined
                    }
                  >
                    {place === "select" ? (
                      <Select
                        className="w-[150px]!"
                        aria-label={`What ${person.name} may do`}
                        value={now || "off"}
                        onValueChange={(value) =>
                          set(person.id, value === "off" ? "" : value)
                        }
                        options={[
                          { value: "off", label: "Not shared" },
                          ...accessOptions,
                        ]}
                      />
                    ) : (
                      <Toggle
                        aria-label={`Share with ${person.name}`}
                        checked={now !== ""}
                        onCheckedChange={(on) =>
                          set(person.id, on ? "change" : "")
                        }
                      />
                    )}
                  </Setting>
                  {place === "under" && now ? (
                    <Segmented
                      block
                      className="mb-3"
                      aria-label={`What ${person.name} may do`}
                      value={now}
                      onValueChange={(value) => set(person.id, value)}
                      options={accessOptions}
                    />
                  ) : null}
                </div>
              );
            })}
            <Setting
              className="border-0 border-t border-solid border-line px-[0]!"
              leading={<Icon icon={UsersThree} />}
              title="Share with the household"
              description="Everyone, also on the shared devices"
            >
              <Toggle aria-label="Share with the household" />
            </Setting>
          </div>
        </Sheet>
      </SheetLayer>
    </>
  );
}

const alex: PickerChoice = {
  id: "alex",
  name: "Alex",
  initial: "A",
  accentClass: "accent-tide",
};

type Entry = {
  title: string;
  words: string;
  note?: boolean;
  with?: PickerChoice[];
};

/** The lists area with its sections; a row without people has the lock. */
function Sections({
  groups,
  notice,
}: {
  groups: { name: string; rows: Entry[] }[];
  notice?: string;
}) {
  return (
    <NarrowPage bar={<TopBar title="Lists" />}>
      <div className="flex flex-col gap-4">
        {notice ? <Banner>{notice}</Banner> : null}
        {groups.map((group) => (
          <section key={group.name} className="flex flex-col gap-2">
            <h2 className="type-caption m-[0] px-2 font-normal tracking-[.04em] text-text-2 uppercase">
              {group.name}
            </h2>
            <Glass className="overflow-hidden rounded-lg">
              <List kind="plain">
                {group.rows.map((row) => (
                  <Row
                    key={row.title}
                    leading={
                      <Icon icon={row.note ? PencilSimple : ListChecks} />
                    }
                    title={row.title}
                    description={row.words}
                    onClick={() => {}}
                    end={
                      row.with ? (
                        <AvatarStack>
                          {row.with.map((person) => (
                            <PersonAvatar key={person.id} person={person} />
                          ))}
                        </AvatarStack>
                      ) : (
                        <Icon icon={Lock} small label="Private" />
                      )
                    }
                  />
                ))}
              </List>
            </Glass>
          </section>
        ))}
        <NewRowView label="New list" onPress={() => {}} />
      </div>
    </NarrowPage>
  );
}

const householdGroup = {
  name: "Household",
  rows: [
    { title: "Shopping", words: "3 left of 8", with: [alex, ...people] },
    { title: "Pantry", words: "12 items", with: [alex, ...people] },
  ],
};

const ownerLists = (
  <Sections
    groups={[
      householdGroup,
      {
        name: "Private",
        rows: [
          { title: "Gift ideas", words: "4 items", with: people.slice(0, 2) },
          { title: "Diary", words: "Call the garage", note: true },
        ],
      },
    ]}
  />
);

const receiverLists = (
  <Sections
    groups={[
      householdGroup,
      {
        name: "Shared with you",
        rows: [{ title: "Gift ideas", words: "Alex · 4 items", with: [alex] }],
      },
      {
        name: "Private",
        rows: [{ title: "Books to read", words: "6 items" }],
      },
    ]}
  />
);

/** The line above the items of a list that somebody else shared. */
function SharedByLine({ words }: { words: string }) {
  return (
    <div className="type-label flex items-center gap-2 px-2 text-text-2">
      <PersonAvatar person={alex} />
      {words}
    </div>
  );
}

const receiverMenu = (
  <OpenList
    above={
      <div className="relative z-[2] flex items-center justify-between">
        <SharedByLine words="Shared by Alex" />
        <MenuButton
          align="end"
          label="List menu"
          defaultOpen
          trigger={(props) => (
            <Button
              kind="quiet"
              size="small"
              iconOnly
              aria-label="List menu"
              {...props}
            >
              <Icon icon={DotsThree} />
            </Button>
          )}
        >
          <MenuItem icon={<Icon icon={PushPin} small />}>Pin list</MenuItem>
          <MenuSeparator />
          <MenuItem danger icon={<Icon icon={X} small />}>
            Remove from my lists
          </MenuItem>
        </MenuButton>
      </div>
    }
  />
);

const arrives = (
  <>
    {receiverLists}
    <div className="absolute inset-x-[0px] top-3 z-[6] flex justify-center">
      <NotificationCard
        fallback="solid"
        className="bg-glass-solid!"
        icon={<Icon icon={ListChecks} small />}
        title="Alex shared a list with you"
        time="now"
        text="Gift ideas"
      />
    </div>
  </>
);

const onlyLook = (
  <OpenList above={<SharedByLine words="Shared by Alex · You can look" />} />
);

const ended = (
  <Sections
    notice="Alex stopped sharing “Gift ideas” with you."
    groups={[
      householdGroup,
      {
        name: "Private",
        rows: [{ title: "Books to read", words: "6 items" }],
      },
    ]}
  />
);

const cutOff = (
  <>
    <OpenList />
    <SheetLayer still>
      <Sheet title="Share “Gift ideas”" onClose={() => {}}>
        <Banner kind="warning">
          Home cannot be reached. Sharing works again when it is back.
        </Banner>
        <div>
          {people.map((person) => (
            <Setting
              key={person.id}
              className="px-[0]!"
              disabled
              leading={<PersonAvatar person={person} />}
              title={person.name}
              description={person.id === "sam" ? "Can change" : undefined}
            >
              <Toggle
                aria-label={`Share with ${person.name}`}
                disabled
                checked={person.id === "sam"}
                onCheckedChange={() => {}}
              />
            </Setting>
          ))}
        </div>
      </Sheet>
    </SheetLayer>
  </>
);

function Phone({ children }: { children: ReactNode }) {
  const widthClass = useWidthClass();
  return (
    <AppLayout
      areas={screenAreas}
      barKeys={["overview", "assistant", "timeline", "chat"]}
      openKey="lists"
      onOpen={() => {}}
      onBarChange={() => {}}
      widthClass={widthClass}
      person={{ name: "Alex", initial: "A", accent: "tide" }}
    >
      <div className="absolute inset-[0px]">{children}</div>
    </AppLayout>
  );
}

const boards = [
  {
    title: "How do you share a list?",
    designs: [
      { key: "a", name: "A. Pick and share", screen: <DesignA /> },
      { key: "b", name: "B. A switch per person", screen: <DesignB /> },
      { key: "c", name: "C. In the list itself", screen: <DesignC /> },
    ],
  },
  {
    title: "Question 1 of 4: where do you choose look or change?",
    designs: [
      {
        key: "under",
        name: "A. Under the switch",
        screen: <AccessDesign place="under" />,
      },
      {
        key: "line",
        name: "B. On the second line",
        screen: <AccessDesign place="line" />,
      },
      {
        key: "select",
        name: "C. One list instead of the switch",
        screen: <AccessDesign place="select" />,
      },
    ],
  },
  {
    title: "Questions 2 and 3 of 4: the lists, and taking one off",
    designs: [
      { key: "owner", name: "Your lists: who has it", screen: ownerLists },
      { key: "receiver", name: "Sam's lists", screen: receiverLists },
      { key: "menu", name: "Sam's menu of the list", screen: receiverMenu },
    ],
  },
  {
    title: "Question 4 of 4: it arrives, only look, it ends, no connection",
    designs: [
      { key: "arrives", name: "It arrives at Sam", screen: arrives },
      { key: "look", name: "Sam may only look", screen: onlyLook },
      { key: "ended", name: "You stopped sharing", screen: ended },
      { key: "cutoff", name: "You are away from home", screen: cutOff },
    ],
  },
];

function Board() {
  const board = boards[Number(params.get("board") ?? 1) - 1];
  if (!board) return null;
  return (
    <main className="flex flex-col gap-5 p-6">
      <h1 className="type-display m-[0]">{board.title}</h1>
      <div className="flex gap-6">
        {board.designs.map((design) => (
          <section key={design.key} className="flex flex-col gap-3">
            <h2 className="type-heading m-[0]">{design.name}</h2>
            <iframe
              title={design.name}
              src={`?design=${design.key}&scheme=${scheme}`}
              width={390}
              height={760}
              className="rounded-lg border border-solid border-line"
            />
          </section>
        ))}
      </div>
    </main>
  );
}

const shown = boards
  .flatMap((board) => board.designs)
  .find((design) => design.key === params.get("design"));
const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <div className={`${scheme} accent-tide bg-bg text-text`}>
      <HeemIconProvider small>
        <ReducedMotionProvider reduced>
          {shown ? <Phone>{shown.screen}</Phone> : <Board />}
        </ReducedMotionProvider>
      </HeemIconProvider>
    </div>,
  );
}

// A page that shows the cards an assistant composes, with sample content, for
// screenshots. Open `cards.html`; `?show=chat`, `inputs`, `states`, `unsure`,
// `contents`, `approval`, `pickers`, `household` or `gone` picks what it shows.

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  Backdrop,
  CardHost,
  ComposedCard,
  type ComposedCardState,
  ReducedMotionProvider,
} from "@heem/ui";
import { type ReactNode, useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  ChatScreen,
  householdCards,
  notificationCards,
  useConversation,
} from "../src";
import "./styles.css";

const basic = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
const ours = "heem.local:cards/1";
const ourNames = [
  "Label",
  "Select",
  "Toggle",
  "Segmented",
  "RadioChoices",
  "TimerCard",
  "AlarmCard",
  "ReminderCard",
  "Checklist",
  "Note",
  "ApprovalPrompt",
  "PersonPicker",
  "DevicePicker",
  "SettingsFields",
];

type Part = { component: string } & Record<string, unknown>;

/** A card as the server sends it: one message, each part with its catalogue. */
function card(
  cardId: string,
  parts: Record<string, Part>,
  dataModel: Record<string, unknown> = {},
) {
  return [
    {
      version: "1.0",
      createSurface: {
        surfaceId: cardId,
        components: Object.entries(parts).map(([id, part]) => ({
          id,
          "@catalogId": ourNames.includes(part.component) ? ours : basic,
          ...part,
        })),
        dataModel,
      },
    },
  ];
}

const at = (path: string) => ({ "@path": path });
const words = (text: string, variant?: string): Part => ({
  component: "Text",
  text,
  ...(variant ? { variant } : {}),
});
const options = (...labels: string[]) =>
  labels.map((label) => ({ label, value: label.toLowerCase() }));
const answer = (name: string) => ({ event: { name } });

const guests = card(
  "guests",
  {
    root: {
      component: "Column",
      children: ["title", "count", "day", "where", "buttons"],
    },
    title: words("Table for Saturday"),
    count: {
      component: "Segmented",
      label: "How many people",
      options: options("2", "4", "6", "8"),
      value: at("/people"),
    },
    day: {
      component: "DateTimeInput",
      label: "Time",
      enableTime: true,
      value: at("/time"),
    },
    where: {
      component: "Toggle",
      label: "Sit outside",
      value: at("/outside"),
    },
    buttons: { component: "Row", children: ["save", "skip"] },
    save: {
      component: "Button",
      child: "saveWords",
      variant: "primary",
      action: answer("book"),
    },
    saveWords: words("Book"),
    skip: { component: "Button", child: "skipWords", action: answer("skip") },
    skipWords: words("Not now"),
  },
  { people: "4", time: "19:30", outside: true },
);

const inputs = card(
  "inputs",
  {
    root: {
      component: "Column",
      children: [
        "title",
        "about",
        "name",
        "notes",
        "code",
        "size",
        "room",
        "when",
        "toggle",
        "tick",
        "slider",
        "segmented",
        "radio",
        "several",
        "chips",
        "buttons",
      ],
    },
    title: { component: "Label", text: "Plan the workshop" },
    about: words("Fill in what you know. The rest can wait.", "caption"),
    name: { component: "TextField", label: "Name", value: at("/name") },
    notes: {
      component: "TextField",
      label: "Notes",
      variant: "longText",
      placeholder: "Anything to bring",
      value: at("/notes"),
    },
    code: {
      component: "TextField",
      label: "Door code",
      variant: "obscured",
      value: at("/code"),
    },
    size: {
      component: "TextField",
      label: "Number of seats",
      variant: "number",
      value: at("/seats"),
    },
    room: {
      component: "Select",
      label: "Room",
      options: options("Kitchen", "Garden", "Studio"),
      value: at("/room"),
    },
    when: {
      component: "DateTimeInput",
      label: "Start",
      enableDate: true,
      enableTime: true,
      value: at("/start"),
    },
    toggle: {
      component: "Toggle",
      label: "Remind everyone",
      value: at("/remind"),
    },
    tick: {
      component: "CheckBox",
      label: "I bring lunch",
      value: at("/lunch"),
    },
    slider: {
      component: "Slider",
      label: "Length in hours",
      min: 1,
      max: 8,
      value: at("/hours"),
    },
    segmented: {
      component: "Segmented",
      label: "Level",
      options: options("Easy", "Middle", "Hard"),
      value: at("/level"),
    },
    radio: {
      component: "RadioChoices",
      label: "Drinks",
      options: options("Coffee", "Tea"),
      value: at("/drinks"),
    },
    several: {
      component: "ChoicePicker",
      label: "Tools",
      variant: "multipleSelection",
      options: options("Paper", "Paint"),
      value: at("/tools"),
    },
    chips: {
      component: "ChoicePicker",
      label: "Days that also work",
      variant: "multipleSelection",
      displayStyle: "chips",
      options: options("Monday", "Tuesday", "Friday"),
      value: at("/days"),
    },
    buttons: { component: "Row", children: ["send", "later"] },
    send: {
      component: "Button",
      child: "sendWords",
      variant: "primary",
      action: answer("send"),
    },
    sendWords: words("Send"),
    later: {
      component: "Button",
      child: "laterWords",
      action: answer("later"),
    },
    laterWords: words("Later"),
  },
  {
    name: "Paper lamps",
    notes: "",
    code: "2468",
    seats: "12",
    room: "studio",
    start: "2027-01-16T10:00:00",
    remind: true,
    lunch: true,
    hours: 3,
    level: "easy",
    drinks: "tea",
    tools: ["paper"],
    days: ["friday"],
  },
);

const contents = card(
  "contents",
  {
    root: { component: "Card", child: "column" },
    column: {
      component: "Column",
      children: ["picture", "tabs", "line", "place", "list", "sound", "row"],
    },
    picture: {
      component: "Image",
      url: "https://pictures.example/hills.png",
      description: "Green hills",
    },
    tabs: {
      component: "Tabs",
      tabs: [
        { title: "Today", child: "today" },
        { title: "Tomorrow", child: "tomorrow" },
      ],
    },
    today: words("Dry until the evening."),
    tomorrow: words("Rain in the morning."),
    line: { component: "Divider" },
    place: { component: "Row", children: ["pin", "placeWords"] },
    pin: { component: "Icon", name: "locationOn" },
    placeWords: words(
      "The path starts behind the old mill and follows the river for an hour.",
    ),
    list: {
      component: "List",
      children: { componentId: "stop", path: "/stops" },
    },
    stop: { component: "Card", child: "stopWords" },
    stopWords: words(""),
    sound: {
      component: "AudioPlayer",
      url: "https://pictures.example/birds.mp3",
      description: "Birds at the river",
    },
    row: { component: "Row", children: ["more", "page"] },
    more: { component: "Modal", trigger: "moreButton", content: "moreColumn" },
    moreButton: {
      component: "Button",
      child: "moreWords",
      action: answer("more"),
    },
    moreWords: words("What to bring"),
    moreColumn: { component: "Column", children: ["bring", "bringDone"] },
    bring: words("Good shoes, water and a warm coat."),
    bringDone: {
      component: "Button",
      child: "bringWords",
      variant: "primary",
      action: answer("ready"),
    },
    bringWords: words("I have it all"),
    page: {
      component: "Button",
      child: "pageWords",
      variant: "borderless",
      action: {
        functionCall: {
          "@call": "openUrl",
          catalogId: basic,
          args: { url: "https://pictures.example/" },
        },
      },
    },
    pageWords: words("Open the map"),
  },
  { stops: [{ name: "The mill" }, { name: "The bridge" }] },
);
// Each row of the list shows its own name.
for (const part of contents[0]?.createSurface.components ?? []) {
  if (part.id === "stopWords") Object.assign(part, { text: at("name") });
}

/** A bridge that brings one conversation, with its card or without it. */
function conversationBridge(withCard: boolean): Bridge {
  const listeners = new Map<string, ((body: unknown) => void)[]>();
  const bring = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) listener(body);
  };
  const say = (line: number, from: string, append: string) =>
    bring("voice.text", { line, from, append, done: true });
  setTimeout(() => {
    say(1, "typed", "Can you book a table for Saturday?");
    say(2, "assistant", "Sure. How many of you, and at what time?");
    if (!withCard) return;
    bring("a2ui.card", {
      card_id: "guests",
      assistant: "juno",
      a2ui_messages: guests,
    });
  }, 50);
  return {
    send: () => 1,
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, [...(listeners.get(type) ?? []), listener]);
      return () => {};
    },
  } as unknown as Bridge;
}

function Chat({ withCard }: { withCard: boolean }) {
  const bridge = useMemo(() => conversationBridge(withCard), [withCard]);
  const { entries, sendTyped } = useConversation(bridge, "juno");
  return (
    <Backdrop className="relative h-[720px] w-[430px] overflow-hidden rounded-xl">
      <ChatScreen
        assistantName="Juno"
        entries={entries}
        widthClass="narrow"
        conversations={[]}
        onSend={sendTyped}
      />
    </Backdrop>
  );
}

const household = card("household", {
  root: {
    component: "Column",
    children: ["title", "timer", "alarm", "reminder", "list", "note"],
  },
  title: words("Here is your Saturday"),
  timer: { component: "TimerCard", timer_id: "timer" },
  alarm: { component: "AlarmCard", timer_id: "alarm" },
  reminder: { component: "ReminderCard", timer_id: "reminder" },
  list: { component: "Checklist", list_id: "shopping" },
  note: { component: "Note", list_id: "plans" },
});

const gone = card("gone", {
  root: { component: "Column", children: ["title", "timer"] },
  title: words("Your egg timer"),
  timer: { component: "TimerCard", timer_id: "nothing" },
});

const setTimer = (
  timerId: string,
  kind: string,
  label: string,
  rest: Record<string, unknown>,
) => ({
  timer: {
    timer_id: timerId,
    kind,
    label,
    set_on: "d1",
    ring_on: "d1",
    repeat_days: [],
    ...rest,
  },
  state: "running",
  switched_on: true,
});

const line = (itemId: string, text: string, ticked = false) => ({
  item_id: itemId,
  item_text: text,
  ticked,
  added_by: "p1",
  added_at: Date.now(),
});

const copies: Record<string, [string, unknown]> = {
  "device_copy.timers_read": [
    "device_copy.timers",
    {
      timers: [
        setTimer("timer", "timer", "Bread in the oven", {
          duration_ms: 900_000,
          next_due_at: Date.now() + 754_000,
        }),
        setTimer("alarm", "alarm", "Get up", {
          minute_of_day: 450,
          repeat_days: ["saturday", "sunday"],
        }),
        setTimer("reminder", "reminder", "Water the plants", {
          minute_of_day: 1080,
          next_due_at: Date.now() + 3_600_000,
        }),
      ],
    },
  ],
  "device_copy.lists_read": [
    "device_copy.lists",
    {
      lists: [
        {
          list_id: "shopping",
          list_name: "Shopping",
          list_kind: "checklist",
          may_make_private: false,
          shared_by_owner: false,
          may_change: true,
          shared_with: [],
          lines: [
            line("1", "Apples", true),
            line("2", "Oat milk"),
            line("3", "Bread"),
          ],
        },
        {
          list_id: "plans",
          list_name: "Saturday plans",
          list_kind: "note",
          may_make_private: false,
          shared_by_owner: false,
          may_change: true,
          shared_with: [],
          lines: [
            line("4", "Swimming at 10:00"),
            line("5", "Lunch with the neighbours"),
            line("6", "Give the drill back"),
          ],
        },
      ],
    },
  ],
  "device_copy.people_read": [
    "device_copy.people",
    { people: [{ person_id: "p1", name: "Sam", has_photo: false }] },
  ],
  "device_copy.identity_read": ["device_copy.identity", { device_id: "d1" }],
};

/** A bridge with one conversation and the copy its cards read. */
function householdBridge(messages: unknown): Bridge {
  const listeners = new Map<string, ((body: unknown) => void)[]>();
  const bring = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) listener(body);
  };
  // For a script: `changeNote({ list_kind: "checklist" })` is the note's kind
  // changed on another device, `changeNote()` the note deleted there.
  (window as unknown as { changeNote: unknown }).changeNote = (
    change?: object,
  ) => {
    const { lists } = copies["device_copy.lists_read"][1] as {
      lists: { list_id: string }[];
    };
    const others = lists.filter((list) => list.list_id !== "plans");
    const note = lists.find((list) => list.list_id === "plans");
    copies["device_copy.lists_read"][1] = {
      lists: change ? [...others, { ...note, ...change }] : others,
    };
    bring("device_copy.lists_changed", {});
  };
  setTimeout(() => {
    bring("voice.text", {
      line: 1,
      from: "typed",
      append: "What do I have on Saturday?",
      done: true,
    });
    bring("a2ui.card", {
      card_id: "shown",
      assistant: "juno",
      a2ui_messages: messages,
    });
  }, 50);
  return {
    send: () => 1,
    request: async (type: string) => {
      const [reply, body] = copies[type] ?? ["none", {}];
      return { type: reply, id: 1, body };
    },
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, [...(listeners.get(type) ?? []), listener]);
      return () => {};
    },
  } as unknown as Bridge;
}

function HouseholdChat({ messages }: { messages: unknown }) {
  const [bridge] = useState(() => householdBridge(messages));
  const [parts] = useState(() => ({ householdCard: householdCards(bridge) }));
  const { entries, sendTyped } = useConversation(bridge, "juno");
  return (
    <CardHost parts={parts}>
      <Backdrop className="relative h-[760px] w-[430px] overflow-hidden rounded-xl">
        <ChatScreen
          assistantName="Juno"
          entries={entries}
          widthClass="narrow"
          conversations={[]}
          onSend={sendTyped}
        />
      </Backdrop>
    </CardHost>
  );
}

const approvalView = {
  assistant_name: "Juno",
  tool_name: "notifications.send",
  tool_description: "Send a notification to a person.",
  rows: [
    {
      label: "To",
      label_is_exact_name: false,
      values: [{ value_kind: "text", value_text: "Sam" }],
    },
    {
      label: "Text",
      label_is_exact_name: false,
      values: [{ value_kind: "text", value_text: "Dinner is at 7." }],
    },
  ],
};

/** A bridge that holds one approval's notification, as it stands. */
function approvalBridge(answer: string | undefined): Bridge {
  const notification = {
    notification_id: "asked",
    title: "Send a notification to Sam.",
    approval_view: approvalView,
    ...(answer ? { answer_text: answer, section: "settled" } : {}),
  };
  return {
    send: () => 1,
    on: (type: string, listener: (body: unknown) => void) => {
      if (type === "notifications.delivered") listener({ notification });
      return () => {};
    },
  } as unknown as Bridge;
}

const approval = card("approval", {
  root: { component: "ApprovalPrompt", notification_id: "asked" },
});

function ApprovalIn({ title, answer }: { title: string; answer?: string }) {
  const [parts] = useState(() => ({
    notificationCard: notificationCards(approvalBridge(answer), () => true),
  }));
  return (
    <Titled title={title}>
      <CardHost parts={parts}>
        <ComposedCard messages={approval} />
      </CardHost>
    </Titled>
  );
}

const pickers = card(
  "pickers",
  {
    root: {
      component: "Column",
      children: ["person", "device", "settings", "send"],
    },
    person: {
      component: "PersonPicker",
      label: "Who is it for?",
      choice: at("/who"),
      several: false,
      allow_guest: true,
      choices: [
        { id: "Sam", name: "Sam", accent: "tide" },
        { id: "Ada", name: "Ada", accent: "ember" },
        { id: "Guest", name: "Guest", guest: true },
      ],
    },
    device: {
      component: "DevicePicker",
      label: "Where should it show?",
      choice: at("/where"),
      several: true,
      choices: [
        { id: "Phone", name: "Phone" },
        { id: "Kitchen screen", name: "Kitchen screen" },
      ],
    },
    settings: {
      component: "SettingsFields",
      heading: "How to tell them",
      children: ["sound", "when"],
    },
    sound: { component: "Toggle", label: "With a sound", value: at("/sound") },
    when: {
      component: "Segmented",
      label: "When",
      options: options("Now", "Tonight"),
      value: at("/when"),
    },
    send: {
      component: "Button",
      child: "sendWords",
      variant: "primary",
      action: answer("send"),
    },
    sendWords: words("Send"),
  },
  { who: ["Ada"], where: ["Kitchen screen"], sound: true, when: "now" },
);

/** A card whose Book leads to the state it is named after. */
function InState({ becomes }: { becomes: ComposedCardState | "refused" }) {
  const [state, setState] = useState<ComposedCardState>("open");
  const [refusal, setRefusal] = useState<string>();
  useEffect(() => {
    if (state !== "waiting" || becomes === "waiting") return;
    if (becomes === "refused") {
      setState("open");
      setRefusal("Too much is waiting right now. Try again.");
    } else setState(becomes);
    if (becomes === "unsure") setRefusal("No reply from home yet.");
  }, [state, becomes]);
  return (
    <ComposedCard
      messages={guests}
      state={state}
      refusal={refusal}
      onAnswer={() => setState("waiting")}
    />
  );
}

function Titled({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-2">
      <span className="type-heading">{title}</span>
      {children}
    </div>
  );
}

function Schemes({ children }: { children: ReactNode }) {
  return (
    <div className="flex">
      {["light", "dark"].map((scheme) => (
        <div
          key={scheme}
          className={`${scheme} accent-tide flex flex-col gap-6 bg-bg p-6 text-text`}
        >
          {children}
        </div>
      ))}
    </div>
  );
}

const pages: Record<string, ReactNode> = {
  chat: (
    <div className="light accent-tide flex gap-6 bg-bg p-6 text-text">
      <Titled title="Before">
        <Chat withCard={false} />
      </Titled>
      <Titled title="After">
        <Chat withCard />
      </Titled>
    </div>
  ),
  inputs: (
    <Schemes>
      <ComposedCard messages={inputs} />
    </Schemes>
  ),
  states: (
    <Schemes>
      <Titled title="In use">
        <InState becomes="open" />
      </Titled>
      <Titled title="Waiting for the server">
        <InState becomes="waiting" />
      </Titled>
      <Titled title="Answered, switched off">
        <InState becomes="answered" />
      </Titled>
      <Titled title="Not taken">
        <InState becomes="refused" />
      </Titled>
    </Schemes>
  ),
  unsure: (
    <Schemes>
      <Titled title="No reply yet">
        <InState becomes="unsure" />
      </Titled>
    </Schemes>
  ),
  contents: (
    <Schemes>
      <ComposedCard messages={contents} />
    </Schemes>
  ),
  approval: (
    <Schemes>
      <ApprovalIn title="Waiting" />
      <ApprovalIn title="Approved" answer="Approved" />
      <ApprovalIn title="Denied" answer="Refused" />
      <ApprovalIn title="Expired" answer="Expired" />
    </Schemes>
  ),
  pickers: (
    <Schemes>
      <ComposedCard messages={pickers} />
    </Schemes>
  ),
  household: (
    <Schemes>
      <HouseholdChat messages={household} />
    </Schemes>
  ),
  gone: (
    <Schemes>
      <HouseholdChat messages={gone} />
    </Schemes>
  ),
};

const root = document.getElementById("root");
const show = new URLSearchParams(location.search).get("show") ?? "inputs";
if (root) {
  createRoot(root).render(
    <HeemIconProvider small>
      <ReducedMotionProvider reduced>
        <div id="shot" className="w-fit">
          {pages[show]}
        </div>
      </ReducedMotionProvider>
    </HeemIconProvider>,
  );
}

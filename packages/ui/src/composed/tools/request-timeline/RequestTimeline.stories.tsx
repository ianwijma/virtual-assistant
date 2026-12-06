import {
  DeviceTablet,
  ListMagnifyingGlass,
  Sparkle,
  User,
  Warning,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Label, Path } from "../../../core/label/Label";
import { Link } from "../../../core/link/Link";
import type { TimingPart } from "../../../core/progress/Progress";
import { List, Row } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { Cell, OnBackdrop } from "../../../core/story/stories";
import { Glass, Surface } from "../../../core/surface/Surface";
import {
  RequestListEmpty,
  RequestPage,
  RequestPageEmpty,
  type RequestPageStep,
  RequestRow,
  type RequestRowProps,
} from "./RequestTimeline";

const meta: Meta<typeof RequestRow> = {
  title: "Tools/Request Timeline",
  component: RequestRow,
};
export default meta;
type Story = StoryObj<typeof RequestRow>;

// A part of the strip: quick by default, `m` for the middle ones, `s` for the slowest.
const q = (time: number): TimingPart => ({ time });
const m = (time: number): TimingPart => ({ time, tone: "middle" });
const s = (time: number): TimingPart => ({ time, tone: "slowest" });

type RowData = Omit<RequestRowProps, "selected" | "onClick">;

const lounge: RowData = {
  time: "09:21",
  who: "Lounge voice page",
  total: "0.71 s",
  asked: "“What time is it”",
  share: 0.25,
  parts: [q(40), m(60), q(150), s(300), q(20), m(140)],
};
const slow: RowData = {
  time: "08:55",
  who: "Alex",
  total: "2.80 s",
  asked: "“Send this to Sam’s phone”",
  share: 1,
  parts: [q(40), m(90), q(300), s(1900), q(70), m(400)],
};
const pasta: RowData = {
  time: "09:41",
  who: "Alex",
  total: "1.42 s",
  asked: "“Set a pasta timer for eight minutes”",
  share: 0.51,
  parts: [q(40), m(85), q(310), s(720), q(45), m(220)],
};
const failed: RowData = {
  time: "08:30",
  who: "Jo",
  state: "failed",
  asked: "“Play some jazz in the kitchen”",
  share: 0.3,
  parts: [q(40), m(60), q(150), q(600)],
};
const running: RowData = {
  time: "09:42",
  who: "Maya",
  state: "running",
  asked: "“Remind me to call the dentist”",
  share: 0.21,
  parts: [q(40), m(70), s(180), q(300)],
};
const composed: RowData = {
  time: "09:38",
  who: "Sam",
  composed: true,
  total: "0.96 s",
  asked: "“What is on the shopping list?”",
  share: 0.34,
  parts: [q(40), m(70), q(200), s(480), q(30), m(140)],
};
const stopAlarm: RowData = {
  time: "08:12",
  who: "Jo",
  total: "0.52 s",
  asked: "“Stop the alarm”",
  share: 0.19,
  parts: [q(40), m(50), q(120), s(200), q(20), m(90)],
};
const lights: RowData = {
  time: "21:02",
  who: "Sam’s phone",
  total: "1.10 s",
  asked: "“Turn the lights off downstairs”",
  share: 0.39,
  parts: [q(40), m(80), q(260), s(520), q(60), m(140)],
};

const noop = () => {};

// Stand-in for the list column, which is another part's: a plain surface with
// a heading and the groups of rows.
function ListColumn({
  width,
  className,
  headless,
  children,
}: {
  width?: number;
  className?: string;
  /** Without the heading, as the page draws the ordinary item beside the request. */
  headless?: boolean;
  children: ReactNode;
}) {
  return (
    <Surface
      className={cx("flex min-w-[0] flex-none flex-col gap-2 p-2", className)}
      style={width === undefined ? undefined : { width }}
    >
      {headless ? null : <div className="px-3 pt-2 type-heading">Requests</div>}
      <div className="flex min-h-[0] flex-1 flex-col gap-2 overflow-auto">
        {children}
      </div>
    </Surface>
  );
}

function Group({ day, children }: { day: string; children: ReactNode }) {
  return (
    <div className="flex flex-col">
      <Label kind="day" className="pl-3">
        {day}
      </Label>
      <List kind="inset" className="p-[0px]!">
        {children}
      </List>
    </div>
  );
}

function Request({
  row,
  selected,
  state,
}: {
  row: RowData;
  selected?: boolean;
  state?: "hover" | "active" | "focus";
}) {
  return (
    <RequestRow
      {...row}
      selected={selected}
      onClick={noop}
      data-state={state}
    />
  );
}

function OneRequest({ row }: { row: RowData }) {
  return (
    <ListColumn width={272} className="max-w-full">
      <Group day="Today">
        <Request row={row} />
      </Group>
    </ListColumn>
  );
}

// Stand-in for the page head, which is another part's.
function PageHead({
  time,
  who,
  asked,
  narrow,
}: {
  time: string;
  who: string;
  asked: string;
  narrow?: boolean;
}) {
  return (
    <div className="flex items-start gap-4 pb-[0px]">
      {narrow ? null : (
        <span className="mt-1 flex size-control flex-none items-center justify-center rounded-md bg-control">
          <ListMagnifyingGlass />
        </span>
      )}
      <div className="flex min-w-[0] flex-1 flex-col gap-1">
        {narrow ? null : <Path parts={["Requests", time]} />}
        <h2 className="type-display in-[.compact]:type-title m-[0]">{`${who}, ${time}`}</h2>
        <p className="type-body m-[0] text-text-2">{asked}</p>
      </div>
    </div>
  );
}

const pastaSteps: RequestPageStep[] = [
  { name: "Wake word", start: 0, duration: 40 },
  {
    name: "Speaker identified",
    start: 40,
    duration: 85,
    note: "Alex",
    noteIcon: <User aria-hidden />,
  },
  { name: "Speech to text", start: 125, duration: 310 },
  { name: "AI model", start: 380, duration: 720 },
  { name: "Tools called", tool: "timers.set", start: 1060, duration: 45 },
  { name: "Text to speech", start: 1200, duration: 220 },
];

const pastaFacts = [
  { label: "Total", value: "1.42 s", mono: true },
  { label: "Person", value: "Alex" },
  { label: "Device", value: "Kitchen tablet" },
];

function PastaPage({
  steps = pastaSteps,
  narrow,
  className,
}: {
  steps?: RequestPageStep[];
  narrow?: boolean;
  className?: string;
}) {
  return (
    <RequestPage
      className={className}
      head={
        <PageHead
          time="09:41"
          who="Alex"
          asked="“Set a pasta timer for eight minutes”"
          narrow={narrow}
        />
      }
      facts={pastaFacts}
      steps={steps}
      total={1420}
    />
  );
}

// The same steps, the model's one carrying the composed screen.
const composedSteps = pastaSteps.map((step) =>
  step.name === "AI model"
    ? {
        ...step,
        noteIcon: <Sparkle aria-hidden />,
        note: (
          <>
            <span>Composed a screen: Timer card</span>
            <Link>Open the screen</Link>
          </>
        ),
      }
    : step,
);

const failedSteps: RequestPageStep[] = [
  { name: "Wake word", start: 0, duration: 40 },
  { name: "Speaker identified", start: 40, duration: 60 },
  { name: "Speech to text", start: 100, duration: 150 },
  { name: "AI model", start: 230, duration: 380 },
  {
    name: "Tools called",
    tool: "music.play",
    start: 600,
    duration: 250,
    failed: true,
    note: "The music service did not answer.",
    noteIcon: <Warning aria-hidden />,
    noteFailed: true,
  },
];

function FailedPage() {
  return (
    <RequestPage
      head={
        <PageHead
          time="08:30"
          who="Jo"
          asked="“Play some jazz in the kitchen”"
        />
      }
      facts={[
        { label: "Result", value: "Failed", failed: true },
        { label: "Person", value: "Jo" },
        { label: "Device", value: "Kitchen tablet" },
      ]}
      steps={failedSteps}
      total={850}
    />
  );
}

// Stand-in for the page's slice of the admin panel: a frame on the page ground.
function Slice({
  width,
  height,
  className,
  children,
}: {
  width: number;
  height: number;
  className?: string;
  children: ReactNode;
}) {
  return (
    <div
      className={cx(
        "relative max-w-full flex-none overflow-hidden rounded-lg border border-line border-solid bg-bg p-2",
        className,
      )}
      style={{ width, height }}
    >
      {children}
    </div>
  );
}

// Stand-in for the side bar, which is another part's.
function SideBar() {
  const groups: [string, string[]][] = [
    ["Household", ["People", "Devices", "Assistants"]],
    ["System", ["AI providers", "Speech", "Modules"]],
    ["Logs", ["Summoning", "Requests", "Admin access", "Audit"]],
  ];
  return (
    <Glass className="flex w-[calc(var(--s-16)*4-var(--s-4))] flex-none flex-col gap-2 p-2 in-[.compact]:w-[calc(var(--s-16)*3+var(--s-6))]">
      {groups.map(([group, names]) => (
        <div key={group} className="flex flex-col">
          <Label>{group}</Label>
          <List kind="inset" className="p-[0px]!">
            {names.map((name) => (
              <Row
                key={name}
                title={name}
                onClick={noop}
                selected={name === "Requests"}
              />
            ))}
          </List>
        </div>
      ))}
    </Glass>
  );
}

function Wide({ height, children }: { height: number; children: ReactNode }) {
  return (
    <Slice width={1000} height={height} className="flex gap-2">
      <SideBar />
      {children}
    </Slice>
  );
}

function FullList() {
  return (
    <ListColumn className="h-full w-[calc(var(--s-16)*4+var(--s-4))] in-[.compact]:w-[calc(var(--s-16)*4-var(--s-2))]">
      <Group day="Today">
        <Request row={running} />
        <Request row={pasta} selected />
        <Request row={composed} />
        <Request row={lounge} />
        <Request row={slow} />
        <Request row={failed} />
        <Request row={stopAlarm} />
      </Group>
      <Group day="Yesterday">
        <Request row={lights} />
      </Group>
    </ListColumn>
  );
}

export const KindsOfRequestRow: Story = {
  name: "Kinds of request row",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Quick request" width={272}>
        <OneRequest row={lounge} />
      </Cell>
      <Cell caption="Slow request: a long strip" width={272}>
        <OneRequest row={slow} />
      </Cell>
      <Cell caption="A step is mostly the model" width={272}>
        <OneRequest row={pasta} />
      </Cell>
    </OnBackdrop>
  ),
};

export const FailedStillRunningComposedAScreen: Story = {
  name: "Failed, still running, composed a screen",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Failed" width={272}>
        <OneRequest row={failed} />
      </Cell>
      <Cell caption="Running" width={272}>
        <OneRequest row={running} />
      </Cell>
      <Cell caption="Composed a screen" width={272}>
        <OneRequest row={composed} />
      </Cell>
    </OnBackdrop>
  ),
};

export const HoverPressedFocusAndChosen: Story = {
  name: "Hover, pressed, focus and chosen",
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="active"]'],
      focusVisible: ['[data-state="focus"] > button'],
    },
  },
  render: () => (
    <OnBackdrop align="top">
      {(
        [
          ["Rest", undefined, false],
          ["Hover", "hover", false],
          ["Pressed", "active", false],
          ["Focus", "focus", false],
          ["Chosen", undefined, true],
        ] as const
      ).map(([caption, state, selected]) => (
        <Cell key={caption} caption={caption} width={272}>
          <ListColumn width={272} className="max-w-full">
            <Group day="Today">
              <Request row={pasta} state={state} selected={selected} />
            </Group>
          </ListColumn>
        </Cell>
      ))}
    </OnBackdrop>
  ),
};

export const ThePageOfOneRequest: Story = {
  name: "The page of one request",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="" width={560}>
        <PastaPage className="w-full" />
      </Cell>
    </OnBackdrop>
  ),
};

export const AFailedStepAndAComposedScreen: Story = {
  name: "A failed step, and a composed screen",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="A failed step" width={500}>
        <div className="w-full">
          <FailedPage />
        </div>
      </Cell>
      <Cell caption="A composed screen" width={500}>
        <PastaPage steps={composedSteps} className="w-full" />
      </Cell>
    </OnBackdrop>
  ),
};

export const InThreeColumnsWide: Story = {
  name: "In three columns, wide",
  render: () => (
    <OnBackdrop align="top">
      <Wide height={700}>
        <FullList />
        <PastaPage className="min-w-[0] flex-1" />
      </Wide>
    </OnBackdrop>
  ),
};

export const ANarrowScreen: Story = {
  name: "A narrow screen",
  render: () => (
    <OnBackdrop align="top">
      <Slice width={320} height={560}>
        <ListColumn className="h-full w-full">
          <Group day="Today">
            <Request row={running} />
            <Request row={pasta} />
            <Request row={composed} />
            <Request row={slow} />
            <Request row={failed} />
          </Group>
        </ListColumn>
      </Slice>
      <Slice width={320} height={560}>
        <PastaPage narrow className="h-full w-full p-3!" />
      </Slice>
    </OnBackdrop>
  ),
};

function Pair({
  caption,
  list,
  page,
}: {
  caption: string;
  list: number;
  page: number;
}) {
  return (
    <>
      <Cell caption={caption} width={list}>
        <ListColumn width={list} className="max-w-full">
          <Group day="Today">
            <Request row={pasta} />
            <Request row={slow} />
          </Group>
        </ListColumn>
      </Cell>
      <Cell caption={caption} width={page}>
        <PastaPage className="w-full" />
      </Cell>
    </>
  );
}

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <OnBackdrop align="top">
      <Pair caption="Roomy" list={320} page={520} />
      <Pair caption="Compact" list={272} page={520} />
    </OnBackdrop>
  ),
};

export const Empty: Story = {
  name: "Empty",
  render: () => (
    <OnBackdrop align="top">
      <Wide height={440}>
        <ListColumn className="h-full" width={272}>
          <RequestListEmpty>No requests yet.</RequestListEmpty>
        </ListColumn>
        <RequestPageEmpty>Choose a request to see its steps.</RequestPageEmpty>
      </Wide>
    </OnBackdrop>
  ),
};

export const IsTheRequestRowAListColumnItem: Story = {
  name: "Is the request row a list column item?",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="An ordinary item (Devices)" width={272}>
        <ListColumn width={272} className="max-w-full" headless>
          <List kind="inset" className="p-[0px]!">
            <Row
              leading={<DeviceTablet />}
              title="Kitchen tablet"
              description="Online · Household tablet"
              end={<Dot kind="success" />}
              onClick={noop}
            />
          </List>
        </ListColumn>
      </Cell>
      <Cell caption="A request: the same item, three lines" width={272}>
        <OneRequest row={pasta} />
      </Cell>
    </OnBackdrop>
  ),
};

export const TheMarkOfAComposedScreen: Story = {
  name: "The mark of a composed screen",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="With the mark" width={272}>
        <OneRequest row={composed} />
      </Cell>
    </OnBackdrop>
  ),
};

export const ATableForLogs: Story = {
  name: "A table for logs",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="A request is a row" width={272}>
        <OneRequest row={lounge} />
      </Cell>
    </OnBackdrop>
  ),
};

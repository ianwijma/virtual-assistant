import {
  Bell,
  ChatCircle,
  ClockCounterClockwise,
  CloudSlash,
  EnvelopeSimple,
  House,
  ListChecks,
  MagnifyingGlass,
  Sparkle,
  SquaresFour,
  Timer,
  X,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Button } from "../../../core/button/Button";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { Label } from "../../../core/label/Label";
import { List, Row } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { Cell, OnBackdrop } from "../../../core/story/stories";
import { Glass, Surface } from "../../../core/surface/Surface";
import { Timeline } from "./Timeline";
import type {
  TimelineDayRow,
  TimelineItemRow,
  TimelineNowRow,
  TimelineRow,
} from "./timeline";

const meta: Meta<typeof Timeline> = {
  title: "Tools/Timeline",
  component: Timeline,
};
export default meta;
type Story = StoryObj<typeof Timeline>;

// Stand-in for the card of a notification, which is another part's. It is the
// row in its card form: glass on a narrow screen, plain on a page.
type CardProps = {
  icon: typeof Bell;
  title: string;
  description?: ReactNode;
  end?: ReactNode;
  plain?: boolean;
  noBlur?: boolean;
  state?: "hover" | "active" | "focus";
  lifted?: boolean;
};

function Card({
  icon,
  title,
  description,
  end,
  plain,
  noBlur,
  state,
  lifted,
}: CardProps) {
  const className = cx(
    plain &&
      "rounded-lg border border-line border-solid bg-control px-3! shadow-none",
    noBlur && !plain && "backdrop-filter-none! bg-glass-flat!",
    lifted &&
      "border-text-3! bg-transparent! shadow-none backdrop-filter-none! [&>*]:opacity-0",
  );
  return (
    <Row
      float={!plain}
      onClick={() => {}}
      leading={<Icon icon={icon} />}
      title={title}
      description={description}
      end={end}
      className={className}
      data-state={state}
    />
  );
}

const pause = (
  <Button size="small" kind="default">
    Pause
  </Button>
);

type Look = Pick<CardProps, "plain" | "noBlur">;

const callMia = (look: Look = {}) => (
  <Card {...look} icon={Bell} title="Call Mia back" description="Reminder" />
);
const bins = (look: Look = {}, state?: CardProps["state"]) => (
  <Card
    {...look}
    icon={Bell}
    title="Bins go out tonight"
    description="Reminder"
    state={state}
  />
);
const pasta = (look: Look = {}) => (
  <Card
    {...look}
    icon={Timer}
    title="Pasta"
    description="Ends at 18:40"
    end={pause}
  />
);
const juno = (look: Look = {}) => (
  <Card
    {...look}
    icon={Sparkle}
    title="Call with Juno"
    description="4 minutes"
  />
);
const tea = (look: Look = {}) => (
  <Card
    {...look}
    icon={Timer}
    title="Tea timer"
    description="Ran for 5 minutes"
  />
);
const parcel = (look: Look = {}) => (
  <Card
    {...look}
    icon={EnvelopeSimple}
    title="Parcel arrives tomorrow"
    description="Email from Jo"
  />
);
const milk = (look: Look = {}) => (
  <Card
    {...look}
    icon={ListChecks}
    title="Sam added milk"
    description="Shopping list"
  />
);
const plants = (look: Look = {}) => (
  <Card {...look} icon={Bell} title="Water the plants" description="Reminder" />
);

const item = (
  id: string,
  when: TimelineItemRow["when"],
  time: string,
  card: ReactNode,
): TimelineItemRow => ({ type: "item", id, when, time, card });
const day = (label: string): TimelineDayRow => ({
  type: "day",
  id: `day-${label}`,
  label,
});
const now = (running?: ReactNode): TimelineNowRow => ({
  type: "now",
  id: "now",
  running,
});

// A frame on the screen, as the page draws it.
function Slice({
  width,
  height,
  top,
  className,
  children,
}: {
  width: number;
  height?: number;
  /** Room for the top bar above and the tab bar under the stream. */
  top?: boolean;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <div
      className={cx(
        "relative flex-none overflow-hidden rounded-lg border border-line border-solid",
        "max-w-full",
        className,
      )}
      style={{ width, height }}
    >
      <div
        className={cx(
          "px-3 pt-3",
          top &&
            "pt-[calc(var(--s-3)+var(--control-h-sm)+var(--s-4)+2px+var(--s-2))] pb-[calc(var(--s-12)+var(--s-1)+var(--s-1)*2+2px+var(--s-3))]",
        )}
      >
        {children}
      </div>
    </div>
  );
}

// Where Now lands under the bar: its gap, its height, and a gap.
const topBarOffset = "calc(var(--s-3)*2+var(--control-h-sm)+var(--s-4)+2px)";

// Stand-ins for the top bar and the tab bar, which are other parts.
function TopBar() {
  return (
    <div className="absolute inset-x-3 top-3 z-[4]">
      <Glass className="flex min-h-[calc(var(--control-h-sm)+var(--s-4)+2px)] items-center rounded-full! py-2 pr-2 pl-4">
        <span className="type-body-strong flex-1">Timeline</span>
        <span className="size-control-sm rounded-full bg-text-3" />
      </Glass>
    </div>
  );
}

const areas: [string, typeof House][] = [
  ["Overview", House],
  ["Juno", Sparkle],
  ["Timeline", ClockCounterClockwise],
  ["Chat", ChatCircle],
];

function TabBar() {
  return (
    <div className="absolute inset-x-2 bottom-3 z-[3]">
      <Glass thick className="flex items-stretch rounded-xl! p-1">
        {[...areas, ["All", SquaresFour] as [string, typeof House]].map(
          ([name, glyph]) => (
            <span
              key={name}
              className={cx(
                "type-caption flex h-[calc(var(--s-12)+var(--s-1))] min-w-[0] flex-1 flex-col items-center justify-center gap-1 tracking-[0]! normal-case",
                name === "Timeline" ? "text-accent-text" : "text-text-2",
              )}
            >
              <Icon icon={glyph} />
              <span>{name}</span>
            </span>
          ),
        )}
      </Glass>
    </div>
  );
}

function Phone({
  height,
  rows,
  sheet,
}: {
  height: number;
  rows: TimelineRow[];
  sheet?: ReactNode;
}) {
  return (
    <Slice width={320} height={height} top>
      <Timeline rows={rows} nowOffsetTop={topBarOffset} />
      <TopBar />
      <TabBar />
      {sheet}
    </Slice>
  );
}

function Stack({ children }: { children: ReactNode }) {
  return <div className="flex w-[340px] max-w-full flex-col">{children}</div>;
}

const glass: Look = {};

const fullDay: TimelineRow[] = [
  item("c1", "coming", "20:15", callMia(glass)),
  item("c2", "coming", "19:30", bins(glass)),
  now(pasta(glass)),
  item("h1", "happened", "18:12", juno(glass)),
  item("h2", "happened", "17:40", tea(glass)),
  item("h3", "happened", "8:10", parcel(glass)),
  item("h4", "happened", "7:54", milk(glass)),
];

export const ADayComingNowAndHappened: Story = {
  name: "A day: coming, Now and happened",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Over the backdrop" width={340}>
        <Slice width={340}>
          <Timeline rows={fullDay} />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const TheThingsOnTheRail: Story = {
  name: "The things on the rail",
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="active"]'],
      focusVisible: ['[data-state="focus"] > button'],
    },
  },
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="What happened: five kinds, dimmed" width={340}>
        <Stack>
          <Timeline
            rows={[
              item("h1", "happened", "17:40", tea(glass)),
              item("h2", "happened", "8:10", parcel(glass)),
              item("h3", "happened", "7:54", milk(glass)),
              item("h4", "happened", "7:30", juno(glass)),
            ]}
          />
        </Stack>
      </Cell>
      <Cell
        caption="What is coming, full: pointed at, pressed, focus"
        width={340}
      >
        <Stack>
          <Timeline
            rows={[
              item("c1", "coming", "20:15", callMia(glass)),
              item("c2", "coming", "19:30", bins(glass, "hover")),
              item(
                "c3",
                "coming",
                "19:00",
                <Card
                  icon={Timer}
                  title="Oven timer"
                  description="Starts when you say"
                  state="active"
                />,
              ),
              item(
                "c4",
                "coming",
                "18:50",
                <Card
                  icon={Bell}
                  title="Take the post out"
                  description="Reminder"
                  state="focus"
                />,
              ),
            ]}
          />
        </Stack>
      </Cell>
      <Cell caption="Now, nothing running" width={340}>
        <Stack>
          <Timeline rows={[now()]} showEmptyLine={false} />
        </Stack>
      </Cell>
      <Cell caption="Now with a running timer; a waiting change" width={340}>
        <Stack>
          <Timeline
            rows={[
              item("c2", "coming", "19:30", bins(glass)),
              now(pasta(glass)),
              {
                ...item(
                  "h1",
                  "happened",
                  "18:12",
                  <Card
                    icon={ListChecks}
                    title="Shopping list"
                    description={
                      <span className="flex items-center gap-1">
                        <Icon icon={CloudSlash} small />
                        Waiting to send
                      </span>
                    }
                  />,
                ),
                waiting: true,
              },
            ]}
          />
        </Stack>
      </Cell>
    </OnBackdrop>
  ),
};

// The sheet a touch lifts the card into: another part's, drawn plainly.
function SheetStandIn() {
  return (
    <div className="absolute inset-[0px] z-[5] flex flex-col justify-end">
      <div className="absolute inset-[0px] bg-[color-mix(in_srgb,var(--bg)_55%,transparent)] backdrop-blur-[2px]" />
      <Glass
        thick
        className="relative mx-[0] flex flex-col gap-2 rounded-b-none! p-4 pt-5"
      >
        <span className="absolute top-2 left-[calc(50%-var(--s-5))] h-1 w-10 rounded-full bg-text-3" />
        <Button
          kind="quiet"
          size="small"
          iconOnly
          aria-label="Close"
          icon={<X />}
          className="absolute! top-2 right-2 z-[1]"
        />
        <div className="flex items-center gap-2 pr-[calc(var(--control-h-sm)+var(--s-2))]">
          <Icon icon={Bell} />
          <span className="type-body-strong flex-1">Bins go out tonight</span>
          <span className="type-caption tracking-[0]! text-text-2 normal-case">
            19:30
          </span>
        </div>
        <span className="type-label text-text-2">Reminder, today</span>
        <div className="flex gap-2 pt-2">
          <Button kind="primary">Done</Button>
          <Button>Snooze</Button>
        </div>
      </Glass>
    </div>
  );
}

export const AnItemWithAButtonAndATouch: Story = {
  name: "An item with a button, and a touch",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="A button at the end of a card" width={340}>
        <Stack>
          <Timeline
            rows={[
              item(
                "c1",
                "coming",
                "19:30",
                <Card
                  icon={Bell}
                  title="Bins out tonight"
                  description="Reminder"
                  end={<Button size="small">Snooze</Button>}
                />,
              ),
              now(pasta(glass)),
              item("h1", "happened", "18:12", juno(glass)),
            ]}
          />
        </Stack>
      </Cell>
      <Cell caption="A touch lifts the card into its sheet" width={320}>
        <Slice width={320} height={480} top>
          <Timeline
            nowOffsetTop={topBarOffset}
            rows={[
              item(
                "c1",
                "coming",
                "19:30",
                <Card
                  icon={Bell}
                  title="Bins go out tonight"
                  description="Reminder"
                  lifted
                />,
              ),
              now(),
              item("h1", "happened", "18:12", juno(glass)),
            ]}
          />
          <TopBar />
          <TabBar />
          <SheetStandIn />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

const severalDays: TimelineRow[] = [
  day("Tomorrow"),
  item(
    "t1",
    "coming",
    "8:00",
    <Card icon={Bell} title="Bin day" description="Reminder" />,
  ),
  day("Today"),
  item("c2", "coming", "19:30", bins(glass)),
  now(pasta(glass)),
  item("h1", "happened", "18:12", juno(glass)),
  item("h3", "happened", "8:10", parcel(glass)),
  item("h4", "happened", "7:54", milk(glass)),
  day("Yesterday"),
  item(
    "y1",
    "happened",
    "18:52",
    <Card icon={Timer} title="Pasta" description="Ran for 8 minutes" />,
  ),
  item(
    "y2",
    "happened",
    "13:05",
    <Card
      icon={EnvelopeSimple}
      title="Dinner on Sunday"
      description="Email from Mia"
    />,
  ),
  day("Friday 27 November"),
  item("f1", "happened", "17:01", plants(glass)),
];

export const SeveralDays: Story = {
  name: "Several days",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Four days, over the backdrop" width={340}>
        <Slice width={340}>
          <Timeline rows={severalDays} />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const AnEmptyDay: Story = {
  name: "An empty day",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Empty: Now and one sentence" width={320}>
        <Slice width={320}>
          <Timeline rows={[now()]} />
        </Slice>
      </Cell>
      <Cell caption="Something to come, nothing yet happened" width={320}>
        <Slice width={320}>
          <Timeline
            rows={[item("c2", "coming", "19:30", bins(glass)), now()]}
          />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const OnANarrowScreen: Story = {
  name: "On a narrow screen",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Narrow, with a stand-in top bar and tab bar" width={320}>
        <Phone
          height={760}
          rows={[
            item("c1", "coming", "20:15", callMia(glass)),
            item("c2", "coming", "19:30", bins(glass)),
            now(pasta(glass)),
            item("h1", "happened", "18:12", juno(glass)),
            item("h2", "happened", "17:40", tea(glass)),
            item("h3", "happened", "8:10", parcel(glass)),
            item("h4", "happened", "7:54", milk(glass)),
            item("h5", "happened", "7:30", plants(glass)),
          ]}
        />
      </Cell>
    </OnBackdrop>
  ),
};

// Stand-in for the side bar, which is another thread's part.
function SideBar() {
  const rows: [string, typeof House][] = [
    ["Overview", House],
    ["Juno", Sparkle],
    ["Timeline", ClockCounterClockwise],
    ["Chat", ChatCircle],
  ];
  return (
    <Glass className="flex w-[240px] flex-none flex-col gap-2 p-2">
      <div className="flex h-control items-center gap-2 rounded-full bg-control px-4 text-text-2">
        <Icon icon={MagnifyingGlass} small />
        <span className="type-body">Search areas</span>
      </div>
      <Label>Your four</Label>
      <List kind="inset" className="p-[0]">
        {rows.map(([name, glyph]) => (
          <Row
            key={name}
            onClick={() => {}}
            selected={name === "Timeline"}
            leading={<Icon icon={glyph} />}
            title={name}
          />
        ))}
      </List>
    </Glass>
  );
}

// Stand-in for the page head, which is another thread's part.
function PageHead() {
  return (
    <div className="flex items-center gap-3">
      <IconBox large>
        <Icon icon={ClockCounterClockwise} />
      </IconBox>
      <div className="flex flex-col">
        <h2 className="type-title m-[0]">Timeline</h2>
        <p className="type-label m-[0] text-text-2">
          What happened today, and what is coming.
        </p>
      </div>
    </div>
  );
}

const plainLook: Look = { plain: true };

const widePage: TimelineRow[] = [
  day("Tomorrow"),
  item(
    "t1",
    "coming",
    "8:00",
    <Card plain icon={Bell} title="Bin day" description="Reminder" />,
  ),
  day("Today"),
  item("c2", "coming", "19:30", bins(plainLook)),
  now(pasta(plainLook)),
  item("h1", "happened", "18:12", juno(plainLook)),
  item("h3", "happened", "8:10", parcel(plainLook)),
  item("h4", "happened", "7:54", milk(plainLook)),
  day("Yesterday"),
  item(
    "y1",
    "happened",
    "18:52",
    <Card plain icon={Timer} title="Pasta" description="Ran for 8 minutes" />,
  ),
  item(
    "y2",
    "happened",
    "13:05",
    <Card
      plain
      icon={EnvelopeSimple}
      title="Dinner on Sunday"
      description="Email from Mia"
    />,
  ),
  day("Friday 27 November"),
  item("f1", "happened", "17:01", plants(plainLook)),
];

export const WideBesideTheSideBar: Story = {
  name: "Wide, beside the side bar",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Wide: the plain page" width={1000}>
        <div
          className="relative flex max-w-full flex-none gap-2 overflow-hidden rounded-lg border border-line border-solid p-2"
          style={{ width: 1000, height: 960 }}
        >
          <SideBar />
          <Surface className="flex min-w-[0] flex-1 flex-col gap-3 overflow-hidden p-4">
            <PageHead />
            <Timeline
              rows={widePage}
              className="w-full max-w-[calc(var(--s-16)*10)]"
            />
          </Surface>
        </div>
      </Cell>
    </OnBackdrop>
  ),
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Roomy" width={340}>
        <div className="roomy">
          <Slice width={340}>
            <Timeline rows={fullDay} />
          </Slice>
        </div>
      </Cell>
      <Cell caption="Compact" width={340}>
        <div className="compact">
          <Slice width={340}>
            <Timeline rows={fullDay} />
          </Slice>
        </div>
      </Cell>
    </OnBackdrop>
  ),
};

const noBlur: Look = { noBlur: true };

export const WhereBlurIsNotPossible: Story = {
  name: "Where blur is not possible",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="No blur: flat glass ground" width={340}>
        <Slice width={340}>
          <Timeline
            rows={[
              item("c1", "coming", "20:15", callMia(noBlur)),
              item("c2", "coming", "19:30", bins(noBlur)),
              now(pasta(noBlur)),
              item("h1", "happened", "18:12", juno(noBlur)),
              item("h2", "happened", "17:40", tea(noBlur)),
            ]}
          />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

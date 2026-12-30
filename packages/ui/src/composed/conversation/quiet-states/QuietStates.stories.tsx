import {
  Bell,
  CaretLeft,
  ChatCircle,
  ClockCounterClockwise,
  Gear,
  House,
  ListChecks,
  Sparkle,
  Timer,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Dot } from "../../../core/badge/Badge";
import { Bubble, Chat } from "../../../core/bubble/Bubble";
import { Icon } from "../../../core/icon/Icon";
import { EmptyLine, Label } from "../../../core/label/Label";
import { WaitLine } from "../../../core/progress/Progress";
import { List, Row, RowTime } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, OnBackdrop } from "../../../core/story/stories";
import { Glass, Surface } from "../../../core/surface/Surface";
import { Toggle } from "../../../core/toggle/Toggle";
import { inLightAndDark } from "../LightAndDark";
import {
  OutOfReachBanner,
  WaitingCount,
  WaitingToSendMark,
} from "./QuietStates";

const meta: Meta<typeof OutOfReachBanner> = {
  title: "Composed/Quiet states",
  component: OutOfReachBanner,
};
export default meta;
type Story = StoryObj<typeof OutOfReachBanner>;

// Stand-ins for the top bar and the screens, drawn here only.
function TopBar({
  title,
  count,
  back,
}: {
  title: string;
  count?: number;
  /** A settings page: the way back, then the title. */
  back?: string;
}) {
  return (
    <div className="flex flex-col">
      <Glass className="flex h-[calc(var(--s-10)+var(--s-1))] items-center gap-3 px-4">
        {back ? (
          <>
            <span className="flex items-center gap-1 type-label">
              <Icon icon={CaretLeft} small />
              {back}
            </span>
            <span className="type-heading flex-1">{title}</span>
          </>
        ) : (
          <span className="type-heading flex-1">{title}</span>
        )}
        {count ? (
          <WaitingCount count={count} form={back ? "number" : "short"} />
        ) : null}
        {back ? null : (
          <Avatar size={32} className="accent-tide" photo name="Alex" />
        )}
      </Glass>
    </div>
  );
}

// A narrow screen: the bar and its quiet parts float over the list.
function Screen({
  title,
  count,
  back,
  top,
  height = 300,
  width = 320,
  room,
  children,
}: {
  title: string;
  count?: number;
  back?: string;
  top?: ReactNode;
  /** A fixed height kept for the banner under the bar. */
  room?: number;
  height?: number;
  width?: number;
  children: ReactNode;
}) {
  return (
    <div
      className="flex max-w-full flex-none flex-col overflow-hidden rounded-lg border border-line border-solid"
      style={{ height, width }}
    >
      <div className="flex-none p-3 pb-[var(--s-2)]">
        <TopBar title={title} count={count} back={back} />
      </div>
      {room ? (
        // The page keeps a fixed room under the bar for the banner (--top-extra), whatever the banner's height.
        <div className="flex-none" style={{ height: room }}>
          {top}
        </div>
      ) : (
        top
      )}
      <div
        className={cx(
          "flex min-h-[0] flex-1 flex-col gap-2 overflow-hidden px-3",
          // Under a banner or the wait line the list keeps a little air; under the bar alone it starts at once.
          room ? "pt-[0]" : top ? "pt-3" : "pt-[2px]",
        )}
      >
        {children}
      </div>
    </div>
  );
}

type Setting = { name: string; on: boolean; waiting?: boolean };

/** The rows of a settings group: a name, and a toggle. */
function SettingRows({ rows }: { rows: Setting[] }) {
  return (
    <Surface className="flex-none overflow-hidden">
      <List>
        {rows.map((row) => (
          <Row
            key={row.name}
            title={
              <span className="flex items-center gap-2 whitespace-normal">
                {row.name}
                {row.waiting ? <Dot kind="accent" /> : null}
              </span>
            }
            description={row.waiting ? <WaitingToSendMark /> : undefined}
            end={<Toggle defaultChecked={row.on} aria-label={row.name} />}
          />
        ))}
      </List>
    </Surface>
  );
}

type Change = {
  icon: typeof Timer;
  title: string;
  sub: ReactNode;
  time: string;
};

const pasta: Change = {
  icon: Timer,
  title: "Pasta",
  sub: "Ends at 18:40",
  time: "18:40",
};
const bin: Change = {
  icon: Bell,
  title: "Bin day is tomorrow",
  sub: "Reminder, 08:00",
  time: "now",
};
const milk = (waiting: boolean): Change => ({
  icon: ListChecks,
  title: "Milk",
  sub: waiting ? <WaitingToSendMark /> : "Shopping list",
  time: "now",
});

function Cards({
  changes,
  showTime = true,
}: {
  changes: Change[];
  showTime?: boolean;
}) {
  return (
    <List kind="float">
      {changes.map((change) => (
        <Row
          key={change.title}
          float
          leading={<Icon icon={change.icon} />}
          title={change.title}
          description={change.sub}
          end={showTime ? <RowTime>{change.time}</RowTime> : undefined}
        />
      ))}
    </List>
  );
}

const sideIcons = [
  { name: "Overview", icon: House },
  { name: "Assistant", icon: Sparkle },
  { name: "Timeline", icon: ClockCounterClockwise },
  { name: "Chat", icon: ChatCircle },
  { name: "Lists", icon: ListChecks },
  { name: "Settings", icon: Gear },
];
const listItems = ["Timers", "Alarms", "Lists", "Notes"];

// A wide page, as the page draws it: a plain side bar, a plain list of
// areas, then the page column with the quiet parts at its top.
function WideThree({
  top,
  title,
  count,
  children,
}: {
  top?: ReactNode;
  /** The page title, with the count of waiting changes beside it. */
  title: string;
  count?: number;
  children: ReactNode;
}) {
  return (
    <div className="compact h-[270px] w-[480px] max-w-full flex-none overflow-hidden rounded-lg border border-line border-solid">
      <div className="grid h-full grid-cols-[52px_118px_minmax(0,1fr)]">
        <div className="flex flex-col items-center gap-3 border-0 border-line border-r border-solid bg-glass py-3 text-text-2">
          {sideIcons.map((one) => (
            <Icon key={one.name} icon={one.icon} />
          ))}
        </div>
        <div className="flex flex-col gap-1 border-0 border-line border-r border-solid px-2 py-3 text-text-2 type-label">
          {listItems.map((item) => (
            <div
              key={item}
              className={cx(
                "rounded-sm p-2",
                item === "Timers" && "bg-accent-soft text-accent-text",
              )}
            >
              {item}
            </div>
          ))}
        </div>
        <div className="min-w-[0] overflow-hidden">
          {top}
          <div className="flex items-center gap-3 px-[var(--pad)] py-3">
            <h2 className="m-[0] type-title">{title}</h2>
            {count ? <WaitingCount count={count} form="wide" /> : null}
          </div>
          <div className="px-[var(--pad)]">{children}</div>
        </div>
      </div>
    </div>
  );
}

export const ThePattern: Story = {
  name: "The pattern",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <OnBackdrop>
      <div className="compact flex max-w-[420px] flex-col gap-4">
        <Cell caption="Waiting: the line">
          <WaitLine still className="w-full" />
        </Cell>
        <Cell caption="Nothing in it: one sentence">
          <EmptyLine className="p-[0]">Nothing here yet.</EmptyLine>
        </Cell>
        <Cell caption="Out of reach: the banner" width={420}>
          <OutOfReachBanner savedAt="14:02" />
        </Cell>
        <Cell caption="Home runs an older version" width={420}>
          <OutOfReachBanner savedAt="14:02" isHomeOlder />
        </Cell>
        <Cell caption="The count of waiting changes">
          <WaitingCount count={2} />
        </Cell>
        <Cell caption="The mark on a change kept on the device">
          <span className="type-label text-text-2">
            <WaitingToSendMark />
          </span>
        </Cell>
      </div>
    </OnBackdrop>
  ),
};

export const WaitingForTheServer: Story = {
  name: "Waiting for the server",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="A list of cards">
        <Screen title="Timers" top={<WaitLine still />}>
          <Cards changes={[pasta, bin, milk(false)]} />
        </Screen>
      </Cell>
      <Cell caption="A settings page">
        <Screen title="Display" back="Settings" top={<WaitLine still />}>
          <Label>Display</Label>
          <SettingRows
            rows={[
              { name: "Dim at night", on: true },
              { name: "Show timers on the idle screen", on: true },
              { name: "Clock style", on: false },
            ]}
          />
          <Label>Sound</Label>
          <SettingRows rows={[{ name: "Chime", on: true }]} />
        </Screen>
      </Cell>
      <Cell caption="A wide page column: the line is flush with the top">
        <WideThree top={<WaitLine still />} title="Timers">
          <Cards changes={[pasta, milk(false)]} />
        </WideThree>
      </Cell>
    </OnBackdrop>
  ),
};

export const NothingInIt: Story = {
  name: "Nothing in it",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="An empty list">
        <Screen title="Timers">
          <EmptyLine>No timers yet.</EmptyLine>
        </Screen>
      </Cell>
      <Cell caption="An empty section">
        <Screen title="Display" back="Settings">
          <Label>Display</Label>
          <SettingRows
            rows={[
              { name: "Dim at night", on: true },
              { name: "Clock style", on: false },
            ]}
          />
          <Label>Saved voices</Label>
          <Surface>
            <EmptyLine>No saved voices yet.</EmptyLine>
          </Surface>
        </Screen>
      </Cell>
      <Cell caption="An empty third column">
        <WideThree title="Notes">
          <Surface>
            <EmptyLine>Nothing to show here yet.</EmptyLine>
          </Surface>
        </WideThree>
      </Cell>
    </OnBackdrop>
  ),
};

export const HomeCannotBeReached: Story = {
  name: "Home cannot be reached",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="A list of cards, one change waiting">
        <Screen
          title="Timers"
          count={1}
          height={360}
          top={<OutOfReachBanner savedAt="14:02" />}
        >
          <Cards changes={[pasta, bin, milk(true)]} />
        </Screen>
      </Cell>
      <Cell caption="A settings page, two changes waiting">
        <Screen
          title="Display"
          back="Settings"
          count={2}
          height={480}
          top={<OutOfReachBanner savedAt="14:02" />}
        >
          <Label>Display</Label>
          <SettingRows
            rows={[
              { name: "Dim at night", on: true, waiting: true },
              { name: "Show timers on the idle screen", on: true },
              { name: "Clock style", on: false, waiting: true },
            ]}
          />
          <Label>Sound</Label>
          <SettingRows rows={[{ name: "Chime", on: true }]} />
        </Screen>
      </Cell>
      <Cell caption="A chat: one line says why nothing comes back">
        <Screen
          title="Juno"
          height={360}
          top={<OutOfReachBanner savedAt="14:02" />}
        >
          <Chat textSize="small">
            <Bubble side="me">Add milk to the list</Bubble>
            <Bubble>Done. Milk is on the shopping list.</Bubble>
          </Chat>
          <EmptyLine className="text-center">
            Juno cannot reach home right now.
          </EmptyLine>
        </Screen>
      </Cell>
      <Cell caption="A wide page column: the count beside the title">
        <WideThree
          title="Timers"
          count={2}
          top={<OutOfReachBanner savedAt="14:02" />}
        >
          <Cards changes={[pasta, milk(true)]} />
        </WideThree>
      </Cell>
    </OnBackdrop>
  ),
};

export const FromOutOfReachToSent: Story = {
  name: "From out of reach to sent",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => {
    const base = [pasta, milk(false)];
    const stills: {
      number: string;
      caption: string;
      banner: boolean;
      waiting: boolean;
    }[] = [
      {
        number: "1",
        caption: "Home cannot be reached. Nothing waits yet.",
        banner: true,
        waiting: false,
      },
      {
        number: "2",
        caption: "A change is made: it is marked, and the bar counts one.",
        banner: true,
        waiting: true,
      },
      {
        number: "3",
        caption: "Home is back: the line shows while it is sent.",
        banner: false,
        waiting: true,
      },
      {
        number: "4",
        caption: "Sent: the mark, the count and the line are gone.",
        banner: false,
        waiting: false,
      },
    ];
    return (
      <OnBackdrop align="top">
        {stills.map((still) => (
          <Cell
            key={still.number}
            caption={`${still.number} ${still.caption}`}
            width={250}
          >
            <Screen
              title="Lists"
              height={340}
              width={250}
              count={still.waiting ? 1 : undefined}
              room={still.banner ? 120 : undefined}
              top={
                still.banner ? (
                  <OutOfReachBanner savedAt="14:02" />
                ) : still.waiting ? (
                  <WaitLine still />
                ) : undefined
              }
            >
              <Cards
                showTime={false}
                changes={still.waiting ? [base[0], milk(true)] : base}
              />
            </Screen>
          </Cell>
        ))}
      </OnBackdrop>
    );
  },
};

export const TheHouseholdTablet: Story = {
  name: "The household tablet",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <OnBackdrop>
      <Cell caption="Out of reach: the banner pushes the screen down">
        <div className="flex h-[300px] w-[520px] max-w-full flex-col overflow-hidden rounded-lg border border-line border-solid">
          <OutOfReachBanner savedAt="14:02" />
          <div className="flex min-h-[0] flex-1 items-center gap-6 px-6">
            <div className="flex-none type-display-xl">14:32</div>
            <div className="min-w-[0] flex-1">
              <Cards changes={[pasta, bin]} showTime={false} />
            </div>
          </div>
        </div>
      </Cell>
    </OnBackdrop>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <OnBackdrop>
      <Screen
        title="Timers"
        count={1}
        height={360}
        top={<OutOfReachBanner savedAt="14:02" />}
      >
        <Cards changes={[pasta, bin, milk(true)]} />
      </Screen>
    </OnBackdrop>
  ),
};

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-3">
        <WaitLine still />
        <EmptyLine className="p-[0]">No timers yet.</EmptyLine>
        <OutOfReachBanner savedAt="14:02" />
        <div className="flex items-center gap-3">
          <WaitingCount count={2} />
          <span className="type-label text-text-2">
            <WaitingToSendMark />
          </span>
        </div>
      </div>
    </StoryGrid>
  ),
};

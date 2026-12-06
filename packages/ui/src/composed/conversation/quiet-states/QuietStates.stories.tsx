import { Bell, ListChecks, Timer } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Icon } from "../../../core/icon/Icon";
import { EmptyLine, Label } from "../../../core/label/Label";
import { WaitLine } from "../../../core/progress/Progress";
import { List, Row, RowTime } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, Cells } from "../../../core/story/stories";
import { Backdrop, Glass, Surface } from "../../../core/surface/Surface";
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
  children,
}: {
  title: string;
  count?: number;
  children?: ReactNode;
}) {
  return (
    <div className="flex flex-col">
      <Glass className="flex h-[calc(var(--s-10)+var(--s-1))] items-center gap-3 px-4">
        <span className="type-heading flex-1">{title}</span>
        {count ? <WaitingCount count={count} /> : null}
        <Avatar size={32} className="accent-tide" photo name="Alex" />
      </Glass>
      {children}
    </div>
  );
}

// A narrow screen: the bar and its quiet parts float over the list.
function Screen({
  title,
  count,
  top,
  height = 300,
  children,
}: {
  title: string;
  count?: number;
  top?: ReactNode;
  height?: number;
  children: ReactNode;
}) {
  return (
    <Backdrop
      className="relative w-[320px] max-w-full overflow-hidden rounded-lg border border-line border-solid"
      style={{ height }}
    >
      <div className="absolute inset-x-[0px] top-[0px] z-10 flex flex-col gap-[0px]">
        <TopBar title={title} count={count} />
        {top}
      </div>
      <div className="absolute inset-[0px] overflow-hidden px-3 pt-[calc(var(--s-10)+var(--s-1)+var(--s-16))]">
        {children}
      </div>
    </Backdrop>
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

// A wide page: the column is plain, and the quiet parts sit at its top.
function Column({
  compact,
  top,
  children,
}: {
  compact?: boolean;
  top?: ReactNode;
  children: ReactNode;
}) {
  return (
    <Backdrop
      className={cx(
        compact && "compact",
        "w-[420px] max-w-full overflow-hidden rounded-lg border border-line border-solid",
      )}
    >
      <Surface className="flex h-[300px] flex-col rounded-[0px] border-0">
        {top}
        <div className="flex flex-1 flex-col gap-2 overflow-hidden p-4">
          {children}
        </div>
      </Surface>
    </Backdrop>
  );
}

export const ThePattern: Story = {
  name: "The pattern",
  render: () => (
    <div className="flex max-w-[420px] flex-col gap-4">
      <Cell caption="Waiting: the line">
        <WaitLine still className="w-full" />
      </Cell>
      <Cell caption="Nothing in it: one sentence">
        <EmptyLine className="p-[0]">Nothing here yet.</EmptyLine>
      </Cell>
      <Cell caption="Out of reach: the banner" width={420}>
        <OutOfReachBanner savedAt="14:02" />
      </Cell>
      <Cells>
        <Cell caption="The count of waiting changes">
          <WaitingCount count={2} />
        </Cell>
        <Cell caption="The mark on a change kept on the device">
          <span className="type-label text-text-2">
            <WaitingToSendMark />
          </span>
        </Cell>
      </Cells>
    </div>
  ),
};

export const WaitingForTheServer: Story = {
  name: "Waiting for the server",
  render: () => (
    <Cells align="top">
      <Cell caption="Narrow: under the top bar">
        <Screen title="Timers" top={<WaitLine still />}>
          <Cards changes={[pasta, bin, milk(false)]} />
        </Screen>
      </Cell>
      <Cell caption="Wide: at the very top of the page column">
        <Column top={<WaitLine still />}>
          <Cards changes={[pasta, bin]} />
        </Column>
      </Cell>
    </Cells>
  ),
};

export const NothingInIt: Story = {
  name: "Nothing in it",
  render: () => (
    <Cells align="top">
      <Cell caption="An empty list">
        <Screen title="Timers">
          <EmptyLine>No timers yet.</EmptyLine>
        </Screen>
      </Cell>
      <Cell caption="An empty section">
        <Screen title="Display">
          <Label>Saved voices</Label>
          <Surface>
            <EmptyLine>No saved voices yet.</EmptyLine>
          </Surface>
        </Screen>
      </Cell>
      <Cell caption="An empty column">
        <Column compact>
          <EmptyLine className="p-[0]">No timers yet.</EmptyLine>
        </Column>
      </Cell>
    </Cells>
  ),
};

export const HomeCannotBeReached: Story = {
  name: "Home cannot be reached",
  render: () => (
    <Cells align="top">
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
      <Cell caption="Wide: the banner at the top of the column">
        <Column top={<OutOfReachBanner savedAt="14:02" />}>
          <Cards changes={[pasta, milk(true)]} showTime={false} />
        </Column>
      </Cell>
      <Cell caption="The admin panel: no copy to show">
        <div className="w-[420px] max-w-full">
          <OutOfReachBanner />
        </div>
      </Cell>
    </Cells>
  ),
};

export const FromOutOfReachToSent: Story = {
  name: "From out of reach to sent",
  render: () => {
    const base = [pasta, milk(false)];
    const stills: { caption: string; banner: boolean; waiting: boolean }[] = [
      {
        caption: "1 Home cannot be reached. Nothing waits yet.",
        banner: true,
        waiting: false,
      },
      {
        caption: "2 A change is made: kept on the device, marked.",
        banner: true,
        waiting: true,
      },
      {
        caption: "3 Home is back: the banner goes, the line shows.",
        banner: false,
        waiting: true,
      },
      {
        caption: "4 Sent: the mark and the count go.",
        banner: false,
        waiting: false,
      },
    ];
    return (
      <Cells align="top">
        {stills.map((still) => (
          <Cell key={still.caption} caption={still.caption} width={320}>
            <Screen
              title="Lists"
              height={340}
              count={still.banner && still.waiting ? 1 : undefined}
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
      </Cells>
    );
  },
};

export const TheHouseholdTablet: Story = {
  name: "The household tablet",
  render: () => (
    <Cell caption="A bar across the top; the rest of the screen is a little smaller. No count of waiting changes.">
      <Backdrop className="flex h-[300px] w-[560px] max-w-full flex-col overflow-hidden rounded-lg border border-line border-solid">
        <OutOfReachBanner savedAt="14:02" />
        <div className="flex flex-1 flex-col gap-2 p-6">
          <div className="type-title">14:32</div>
          <Cards changes={[pasta, bin]} showTime={false} />
        </div>
      </Backdrop>
    </Cell>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Screen
      title="Timers"
      count={1}
      height={360}
      top={<OutOfReachBanner savedAt="14:02" />}
    >
      <Cards changes={[pasta, bin, milk(true)]} />
    </Screen>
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

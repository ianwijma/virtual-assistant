import { Bell, CaretLeft, ListChecks, Timer } from "@heem/assets/icons";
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
import { Cell, Cells } from "../../../core/story/stories";
import { Backdrop, Glass, Surface } from "../../../core/surface/Surface";
import { Toggle } from "../../../core/toggle/Toggle";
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
  children,
}: {
  title: string;
  count?: number;
  back?: string;
  top?: ReactNode;
  height?: number;
  children: ReactNode;
}) {
  return (
    <Backdrop
      className="flex w-[320px] max-w-full flex-col overflow-hidden rounded-lg border border-line border-solid"
      style={{ height }}
    >
      <div className="flex-none p-3 pb-[var(--s-2)]">
        <TopBar title={title} count={count} back={back} />
      </div>
      {top}
      <div className="flex min-h-[0] flex-1 flex-col gap-2 overflow-hidden px-3 pt-3">
        {children}
      </div>
    </Backdrop>
  );
}

type Setting = { name: string; on: boolean; waiting?: boolean };

/** The rows of a settings group: a name, and a toggle. */
function SettingRows({ rows }: { rows: Setting[] }) {
  return (
    <Surface className="overflow-hidden">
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

// A wide page: the column is plain, and the quiet parts sit at its top.
function Column({
  compact,
  top,
  title,
  count,
  children,
}: {
  compact?: boolean;
  top?: ReactNode;
  /** The page title, with the count of waiting changes beside it. */
  title?: string;
  count?: number;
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
          {title ? (
            <div className="flex items-center gap-3">
              <h2 className="m-[0] type-title">{title}</h2>
              {count ? <WaitingCount count={count} form="wide" /> : null}
            </div>
          ) : null}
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
        <Screen title="Display" back="Settings" height={420}>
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
        <Column title="Notes">
          <Surface>
            <EmptyLine>Nothing to show here yet.</EmptyLine>
          </Surface>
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
      <Cell caption="A settings page, two changes waiting">
        <Screen
          title="Display"
          back="Settings"
          count={2}
          height={560}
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
          height={440}
          top={<OutOfReachBanner savedAt="14:02" />}
        >
          <Chat>
            <Bubble side="me">Add milk to the list</Bubble>
            <Bubble>Done. Milk is on the shopping list.</Bubble>
          </Chat>
          <p className="m-[0] p-3 text-center text-text-2 type-body">
            Juno cannot reach home right now.
          </p>
        </Screen>
      </Cell>
      <Cell caption="A wide page column: the count beside the title">
        <Column
          title="Timers"
          count={2}
          top={<OutOfReachBanner savedAt="14:02" />}
        >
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
              count={still.waiting ? 1 : undefined}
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
    <Cell caption="Out of reach: the banner pushes the screen down">
      <Backdrop className="flex h-[300px] w-[560px] max-w-full flex-col overflow-hidden rounded-lg border border-line border-solid">
        <OutOfReachBanner savedAt="14:02" />
        <div className="flex flex-1 items-center justify-between gap-4 overflow-hidden p-6">
          <div className="type-display-xl">14:32</div>
          <div className="w-[150px] flex-none">
            <Cards changes={[pasta, bin]} showTime={false} />
          </div>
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

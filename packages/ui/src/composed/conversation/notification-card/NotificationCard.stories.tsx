import {
  Alarm,
  Bell,
  ChatCircle,
  Clock,
  Envelope,
  ListChecks,
  ShieldCheck,
  Sparkle,
  Timer,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Bubble, Chat } from "../../../core/bubble/Bubble";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { List, Row, RowTime } from "../../../core/row/Row";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, OnBackdrop, Wallpaper } from "../../../core/story/stories";
import { Backdrop, Glass, Surface } from "../../../core/surface/Surface";
import { StandInTabBar } from "../conversation/StandInCard";
import { inLightAndDark } from "../LightAndDark";
import {
  NotificationCard,
  type NotificationCardProps,
  type NotificationEntry,
  NotificationShowLess,
  NotificationStack,
} from "./NotificationCard";

const meta: Meta<typeof NotificationCard> = {
  title: "Composed/Notification card",
  component: NotificationCard,
};
export default meta;
type Story = StoryObj<typeof NotificationCard>;

const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

const timer: NotificationCardProps = {
  icon: <Icon icon={Timer} />,
  title: "Pasta timer",
  time: "now",
  text: "Eight minutes are up.",
};
const reminder: NotificationCardProps = {
  icon: <Icon icon={Alarm} />,
  title: "Reminder",
  time: "now",
  text: "Water the plants.",
};
const email: NotificationCardProps = {
  icon: <Icon icon={Envelope} />,
  title: "New email",
  time: "2 m",
  text: "From Jo: Saturday plans.",
};
const question: NotificationCardProps = {
  icon: <Icon icon={Sparkle} />,
  title: "Juno asks",
  time: "3 m",
  text: "Add milk to the shopping list?",
};
const list: NotificationCardProps = {
  icon: <Icon icon={ListChecks} />,
  title: "Shopping list",
  time: "5 m",
  text: "Sam added milk.",
};

const entries: NotificationEntry[] = [
  { id: "timer", ...timer },
  {
    id: "email",
    icon: <Icon icon={Envelope} />,
    title: "New email",
    time: "1 m",
    text: "From Jo: Saturday plans.",
  },
  {
    id: "list",
    icon: <Icon icon={ListChecks} />,
    title: "Shopping list",
    time: "2 m",
    text: "Sam added milk.",
  },
  {
    id: "door",
    icon: <Icon icon={Bell} />,
    title: "Front door",
    time: "4 m",
    text: "Someone rang the bell.",
  },
  {
    id: "calendar",
    icon: <Icon icon={Clock} />,
    title: "Calendar",
    time: "6 m",
    text: "Dentist at 15:30.",
  },
  {
    id: "message",
    icon: <Icon icon={ChatCircle} />,
    title: "Message",
    time: "9 m",
    text: "Mia: Running late.",
  },
  {
    id: "reminder",
    icon: <Icon icon={Alarm} />,
    title: "Reminder",
    time: "12 m",
    text: "Water the plants.",
  },
  {
    id: "backup",
    icon: <Icon icon={ShieldCheck} />,
    title: "Backup",
    time: "15 m",
    text: "Finished without errors.",
  },
];

const column = "flex w-[340px] max-w-full flex-col gap-2";

export const OneCard: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "One card",
  render: () => (
    <OnBackdrop>
      <NotificationCard {...timer} />
    </OnBackdrop>
  ),
};

export const Kinds: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <OnBackdrop>
      <div className={column}>
        <NotificationCard {...timer} />
        <NotificationCard {...reminder} />
        <NotificationCard {...email} />
        <NotificationCard {...question} />
        <NotificationCard {...list} />
      </div>
    </OnBackdrop>
  ),
};

export const LongWords: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Long words",
  render: () => (
    <OnBackdrop>
      <NotificationCard
        icon={<Icon icon={Envelope} />}
        title="A very long name of a source that does not fit on the line"
        time="now"
        text="From Jo: Saturday plans, the barbecue at the lake and who brings the chairs and the salad"
      />
    </OnBackdrop>
  ),
};

export const TheStackOfThree: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "The stack of three",
  render: () => (
    <OnBackdrop>
      <NotificationStack notifications={entries.slice(0, 3)} />
    </OnBackdrop>
  ),
};

export const TheDeckBehindTheThird: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "The deck behind the third",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Four waiting: one edge">
        <NotificationStack notifications={entries.slice(0, 4)} />
      </Cell>
      <Cell caption="Seven waiting: two edges, the rest hidden">
        <NotificationStack notifications={entries.slice(0, 7)} />
      </Cell>
    </OnBackdrop>
  ),
};

function Screen({ children }: { children: React.ReactNode }) {
  return (
    <Wallpaper className="compact relative h-[400px] w-[560px] max-w-full overflow-hidden rounded-lg border border-glass-edge border-solid">
      <Surface className="absolute top-3 bottom-3 left-3 w-[150px]" />
      <div className="absolute top-3 right-3">{children}</div>
    </Wallpaper>
  );
}

export const OpenedAsOneLongList: Story = {
  name: "Opened as one long list",
  render: () => (
    <Cell caption="Eight cards; the screen's foot cuts the list">
      <Screen>
        <NotificationStack notifications={entries} open />
      </Screen>
    </Cell>
  ),
};

export const ShowLessPill: Story = {
  name: "The Show less pill",
  parameters: pseudo,
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Resting">
        <NotificationShowLess />
      </Cell>
      <Cell caption="Hover">
        <NotificationShowLess data-state="hover" />
      </Cell>
      <Cell caption="Pressed">
        <NotificationShowLess data-state="active" />
      </Cell>
      <Cell caption="Focus">
        <NotificationShowLess data-state="focus" />
      </Cell>
    </OnBackdrop>
  ),
};

export const NeedsAnAnswerAndExpired: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "A card that needs an answer, and an expired one",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Needs an answer">
        <NotificationCard
          icon={<Icon icon={Sparkle} />}
          title="Add milk to the list?"
          text="Juno asks. Answer it in Notifications."
          state="asking"
        />
      </Cell>
      <Cell caption="Expired">
        <NotificationCard
          icon={<Icon icon={Sparkle} />}
          title="Add milk to the list?"
          text="Juno asked. It was not answered in time."
          state="expired"
        />
      </Cell>
    </OnBackdrop>
  ),
};

// A narrow screen, drawn here only: the top bar and the tab bar are stand-ins.
function NarrowSlice({
  title,
  on,
  dot,
  children,
}: {
  title: string;
  on: string;
  dot?: boolean;
  children: ReactNode;
}) {
  return (
    <div className="relative h-[470px] w-[320px] max-w-full overflow-hidden rounded-lg border border-solid border-line">
      <div className="px-3 pt-[calc(var(--s-3)+var(--control-h-sm)+var(--s-4)+2px+var(--s-2))]">
        {children}
      </div>
      <Glass className="absolute top-3 right-3 left-3 z-[3] flex h-[calc(var(--s-10)+var(--s-1))] items-center gap-3 px-4">
        <span className="type-heading flex-1">{title}</span>
        <Avatar size={32} className="accent-tide" photo name="Alex" />
      </Glass>
      <StandInTabBar on={on} dot={dot} />
    </div>
  );
}

export const NarrowForm: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Narrow form: a row in the Overview",
  render: () => (
    <OnBackdrop>
      <div className="flex flex-wrap items-start gap-x-6 gap-y-4">
        <Cell caption="In the Overview">
          <NarrowSlice title="Overview" on="Overview">
            <List kind="float">
              <Row
                float
                fresh
                leading={<Icon icon={Envelope} />}
                title="New email"
                description="From Jo: Saturday plans."
                end={
                  <>
                    <RowTime>now</RowTime>
                    <Chip kind="accent">New</Chip>
                  </>
                }
              />
              <Row
                float
                leading={<Icon icon={Timer} />}
                title="Pasta"
                description="Ends at 18:40"
                end={<Button size="small">Pause</Button>}
              />
              <Row
                float
                leading={<Icon icon={ListChecks} />}
                title="Shopping list"
                description="Sam added milk"
                end={<RowTime>1 h</RowTime>}
              />
              <Row
                float
                dimmed
                leading={<Icon icon={ShieldCheck} />}
                title="Backup"
                description="Finished without errors"
                end={<RowTime>9 h</RowTime>}
              />
            </List>
          </NarrowSlice>
        </Cell>
        <Cell caption="In Chat: a dot on the Overview tab">
          <NarrowSlice title="Chat" on="Chat" dot>
            <Chat className="px-3">
              <Bubble side="me">Set a timer for pasta, 8 minutes</Bubble>
              <Bubble>Done. Eight minutes, ending at 18:40.</Bubble>
              <Bubble side="me">Thanks</Bubble>
            </Chat>
          </NarrowSlice>
        </Cell>
      </div>
    </OnBackdrop>
  ),
};

export const OnAWallpaperAndOnTheBackdrop: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "On a wallpaper and on the backdrop",
  render: () => (
    <div className="flex flex-col gap-4">
      <Cell caption="Over a wallpaper">
        <Wallpaper className="rounded-xl p-6">
          <div className={column}>
            <NotificationCard {...timer} />
            <NotificationCard {...email} time="1 m" />
          </div>
        </Wallpaper>
      </Cell>
      <Cell caption="Over the backdrop">
        <Backdrop className="rounded-xl p-6">
          <div className={column}>
            <NotificationCard {...timer} />
            <NotificationCard {...email} time="1 m" />
          </div>
        </Backdrop>
      </Cell>
    </div>
  ),
};

export const WithoutBlur: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Without blur",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="No blur: a flat tint">
        <FallbackStack fallback="no-blur" />
      </Cell>
      <Cell caption="Solid, with a thin line">
        <FallbackStack fallback="solid" />
      </Cell>
    </OnBackdrop>
  ),
};

function FallbackStack({ fallback }: { fallback: "no-blur" | "solid" }) {
  return (
    <NotificationStack
      fallback={fallback}
      notifications={entries.slice(0, 5)}
    />
  );
}

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Roomy: 72 high">
        <NotificationStack notifications={entries.slice(0, 3)} />
      </Cell>
      <Cell caption="Compact: 68 high">
        <div className="compact">
          <NotificationStack notifications={entries.slice(0, 3)} />
        </div>
      </Cell>
    </OnBackdrop>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Screen>
      <NotificationStack notifications={entries} />
    </Screen>
  ),
};

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Backdrop className="rounded-lg p-3">
        <NotificationStack notifications={entries.slice(0, 5)} />
        <div className="mt-3 flex flex-col gap-2">
          <NotificationCard
            icon={<Icon icon={Sparkle} />}
            title="Add milk to the list?"
            text="Juno asks. Answer it in Notifications."
            state="asking"
          />
          <NotificationCard
            icon={<Icon icon={Sparkle} />}
            title="Add milk to the list?"
            text="Juno asked. It was not answered in time."
            state="expired"
          />
        </div>
      </Backdrop>
    </StoryGrid>
  ),
};

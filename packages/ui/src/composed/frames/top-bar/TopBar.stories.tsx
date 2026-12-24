import {
  ChatCircle,
  ClockCounterClockwise,
  Gear,
  House,
  ListChecks,
  Sparkle,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Banner } from "../../../core/banner/Banner";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { WaitLine } from "../../../core/progress/Progress";
import { Cell } from "../../../core/story/stories";
import { Surface } from "../../../core/surface/Surface";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { stillStates } from "../story/stillStates";
import { Stage, Viewport } from "../story/Viewport";
import { TopBar, TopDock, TopRoom, TopWide } from "./TopBar";

const meta: Meta<typeof TopBar> = {
  title: "Composed/Top bar",
  component: TopBar,
  decorators: [stillStates],
};
export default meta;
type Story = StoryObj<typeof TopBar>;

// This page puts the caption under the drawing (`.cap-under` after it).
function Captioned({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <div className="flex min-w-[0px] flex-col gap-[10px]">
      {children}
      <span className="text-[11px] leading-[14px] [font-weight:500] text-text-2">
        {caption}
      </span>
    </div>
  );
}

const person = <Avatar photo className="accent-tide" />;

// The pointer states are stills from the pseudo-states addon.
const pseudo = {
  pseudo: {
    hover: [
      '[data-state="back-hover"] [data-top-back]',
      '[data-state="avatar-hover"] [data-top-avatar]',
    ],
    active: [
      '[data-state="back-pressed"] [data-top-back]',
      '[data-state="avatar-pressed"] [data-top-avatar]',
    ],
    focusVisible: [
      '[data-state="back-focus"] [data-top-back]',
      '[data-state="avatar-focus"] [data-top-avatar]',
    ],
  },
};

const settings: [string, boolean][] = [
  ["Wake word", true],
  ["Idle timers", true],
  ["Night dimming", false],
  ["Quiet hours", false],
  ["Weather", true],
  ["Charging screen", false],
];

function SettingRows({ count = settings.length }: { count?: number }) {
  return (
    <Surface>
      {settings.slice(0, count).map(([title, on]) => (
        <Setting key={title} title={title}>
          <Toggle checked={on} />
        </Setting>
      ))}
    </Surface>
  );
}

// The screen under the bar: a settings page that scrolls under the pill.
function Screen({
  height,
  extra,
  children,
}: {
  height: number;
  /** What a wait line or a banner adds to the room kept at the top. */
  extra?: string;
  children: ReactNode;
}) {
  return (
    <Viewport width={320} height={height}>
      <TopRoom extra={extra} className="px-3">
        <SettingRows />
      </TopRoom>
      <TopDock>{children}</TopDock>
    </Viewport>
  );
}

function Bars({ children }: { children: ReactNode }) {
  return (
    <Stage ground="bare">
      <div className="flex w-full max-w-[340px] flex-col gap-[14px] [&_figure]:w-full [&_figure>[data-top-bar]]:w-full">
        {children}
      </div>
    </Stage>
  );
}

const root = <TopBar title="Overview" avatar={person} />;
const drilled = <TopBar title="Wake word" backLabel="Settings" />;

function Kinds() {
  return (
    <Bars>
      <Cell caption="Root of an area: title and avatar">{root}</Cell>
      <Cell caption="One level in: the back link names Settings">
        {drilled}
      </Cell>
      <Cell caption="Two levels in: the back link names Wake word">
        <TopBar title="Sensitivity" backLabel="Wake word" />
      </Cell>
      <Cell caption="Drilled in with one small action at the end">
        <TopBar
          title="Wake word"
          backLabel="Settings"
          action={
            <Button kind="quiet" size="small">
              Edit
            </Button>
          }
        />
      </Cell>
      <Cell caption="A long title is cut with dots; the ends keep their room">
        <TopBar
          title="Speech recognition and the wake word for every room in the house"
          backLabel="Settings"
        />
      </Cell>
      <Cell caption="A long back link is cut too; the title keeps the middle">
        <TopBar title="Sensitivity" backLabel="Voice and speech settings" />
      </Cell>
    </Bars>
  );
}

function OnANarrowScreen() {
  return (
    <Stage ground="bare">
      <div className="flex flex-wrap items-start gap-4">
        <Captioned caption="At the root">
          <Screen height={290}>{root}</Screen>
        </Captioned>
        <Captioned caption="Drilled in">
          <Screen height={290}>{drilled}</Screen>
        </Captioned>
      </div>
    </Stage>
  );
}

function ChangesWaiting() {
  return (
    <Bars>
      <Cell caption="Root, two changes waiting">
        <TopBar title="Overview" avatar={person} waitingCount={2} />
      </Cell>
      <Cell caption="Drilled in, two changes waiting">
        <TopBar title="Wake word" backLabel="Settings" waitingCount={2} />
      </Cell>
      <Cell caption="A long title and a count of 12">
        <TopBar
          title="Speech recognition and the wake word"
          backLabel="Settings"
          waitingCount={12}
        />
      </Cell>
    </Bars>
  );
}

// The line is drawn at rest here; its sweep is core progress.
const lineRoom = "calc(var(--s-2) + var(--s-1) - 1px)";

function WaitingForTheServer() {
  return (
    <Stage ground="bare">
      <div className="flex flex-wrap items-start gap-4">
        <Captioned caption="At the root">
          <Screen height={290} extra={lineRoom}>
            {root}
            <WaitLine still />
          </Screen>
        </Captioned>
        <Captioned caption="Drilled in">
          <Screen height={290} extra={lineRoom}>
            {drilled}
            <WaitLine still />
          </Screen>
        </Captioned>
      </div>
    </Stage>
  );
}

const unreachable = (
  <Banner kind="warning" action={<Button size="small">Try again</Button>}>
    Home cannot be reached. Showing the copy from 14:02.
  </Banner>
);

function OutOfReach() {
  return (
    <Stage ground="bare">
      <div className="flex flex-wrap items-start gap-4">
        <Captioned caption="At the root">
          <Screen height={330} extra="72px">
            <TopBar title="Overview" avatar={person} waitingCount={2} />
            {unreachable}
          </Screen>
        </Captioned>
        <Captioned caption="Drilled in">
          <Screen height={330} extra="72px">
            <TopBar title="Wake word" backLabel="Settings" waitingCount={2} />
            {unreachable}
          </Screen>
        </Captioned>
      </div>
    </Stage>
  );
}

// The side bar and the list column are stand-ins, for this page only.
const standInAreas = [
  House,
  Sparkle,
  ClockCounterClockwise,
  ChatCircle,
  ListChecks,
  Gear,
];
const standInPages = [
  "Voice",
  "Wake word",
  "Display",
  "Notifications",
  "Devices",
];

function WideScreen({ children }: { children: ReactNode }) {
  return (
    <Viewport width={480} height={270} className="compact">
      <div className="grid h-full grid-cols-[52px_118px_minmax(0,1fr)]">
        <div className="flex flex-col items-center gap-3 border-0 border-r border-solid border-line bg-glass py-3 text-text-2">
          {standInAreas.map((glyph) => (
            <Icon key={glyph.displayName} icon={glyph} />
          ))}
        </div>
        <div className="type-label flex flex-col gap-1 border-0 border-r border-solid border-line px-2 py-3 text-text-2">
          {standInPages.map((name, index) => (
            <div
              key={name}
              className={
                index === 0
                  ? "rounded-sm bg-accent-soft p-2 text-accent-text"
                  : "rounded-sm p-2"
              }
            >
              {name}
            </div>
          ))}
        </div>
        <div className="min-w-[0] overflow-hidden">
          {children}
          <div className="px-pad">
            <SettingRows count={4} />
          </div>
        </div>
      </div>
    </Viewport>
  );
}

function OnAMediumOrWideScreen() {
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <Captioned caption="Home reachable: nothing extra at the top of the page">
          <WideScreen>
            <TopWide title="Voice" />
          </WideScreen>
        </Captioned>
      </Stage>
      <Stage ground="bare">
        <Captioned caption="Waiting for the server">
          <WideScreen>
            <TopWide title="Voice" waitLine={<WaitLine still />} />
          </WideScreen>
        </Captioned>
      </Stage>
      <Stage ground="bare">
        <Captioned caption="Out of reach, two changes waiting">
          <WideScreen>
            <TopWide
              title="Voice"
              waitingCount={2}
              banner={
                <Banner
                  kind="warning"
                  action={<Button size="small">Try again</Button>}
                >
                  Home cannot be reached. Saved copy from 14:02.
                </Banner>
              }
            />
          </WideScreen>
        </Captioned>
      </Stage>
    </div>
  );
}

function PressedAndFocused() {
  const states: [string, string, ReactNode][] = [
    ["back-hover", "Back link, hover", drilled],
    ["back-pressed", "Back link, pressed", drilled],
    ["back-focus", "Back link, focus", drilled],
    ["avatar-hover", "Avatar, hover", root],
    ["avatar-pressed", "Avatar, pressed", root],
    ["avatar-focus", "Avatar, focus", root],
  ];
  return (
    <Bars>
      {states.map(([state, caption, bar]) => (
        <div key={state} data-state={state}>
          <Cell caption={caption}>{bar}</Cell>
        </div>
      ))}
    </Bars>
  );
}

function RoomyAndCompact() {
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <div className="flex w-full max-w-[340px] flex-col gap-[14px] [&_figure]:w-full [&_figure>[data-top-bar]]:w-full">
          <Cell caption="Roomy">
            <TopBar title="Wake word" backLabel="Settings" waitingCount={2} />
          </Cell>
          <Cell caption="Roomy, root">
            <TopBar title="Overview" avatar={person} waitingCount={2} />
          </Cell>
        </div>
      </Stage>
      <Stage ground="bare" className="compact">
        <div className="flex w-full max-w-[340px] flex-col gap-[14px] [&_figure]:w-full [&_figure>[data-top-bar]]:w-full">
          <Cell caption="Compact">
            <TopBar title="Wake word" backLabel="Settings" waitingCount={2} />
          </Cell>
          <Cell caption="Compact, root">
            <TopBar title="Overview" avatar={person} waitingCount={2} />
          </Cell>
        </div>
      </Stage>
    </div>
  );
}

function NoBlur() {
  const bar = (fallback: "no-blur" | "solid") => (
    <TopBar
      title="Wake word"
      backLabel="Settings"
      waitingCount={2}
      fallback={fallback}
    />
  );
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <Captioned caption="No blur">
          <Screen height={290}>{bar("no-blur")}</Screen>
        </Captioned>
      </Stage>
      <Stage ground="bare">
        <Captioned caption="Solid">
          <Screen height={290}>{bar("solid")}</Screen>
        </Captioned>
      </Stage>
    </div>
  );
}

const sections: [string, ReactNode][] = [
  ["Kinds", <Kinds key="kinds" />],
  ["On a narrow screen", <OnANarrowScreen key="narrow" />],
  ["Changes waiting", <ChangesWaiting key="waiting" />],
  ["Waiting for the server", <WaitingForTheServer key="server" />],
  ["Out of reach", <OutOfReach key="reach" />],
  ["On a medium or wide screen", <OnAMediumOrWideScreen key="wide" />],
  ["Pressed and focused", <PressedAndFocused key="pressed" />],
  ["Roomy and compact", <RoomyAndCompact key="density" />],
  ["Where glass cannot be blurred", <NoBlur key="blur" />],
];

export const WholePage: Story = {
  name: "Whole page",
  parameters: pseudo,
  render: () => (
    <div className="flex w-[880px] max-w-full flex-col gap-8">
      {sections.map(([name, content]) => (
        <section key={name} className="flex flex-col gap-3">
          <h2 className="type-body-strong m-[0]">{name}</h2>
          {content}
        </section>
      ))}
    </div>
  ),
};

export const KindsOfTheBar: Story = { name: "Kinds", render: () => <Kinds /> };

export const OnANarrowScreenStory: Story = {
  name: "On a narrow screen",
  render: () => <OnANarrowScreen />,
};

export const LongTitleOnAPhone: Story = {
  name: "A long title on a phone",
  render: () => (
    <Viewport width={360} height={140}>
      <TopDock>
        <TopBar title="Suggest a feature" backLabel="Settings" />
      </TopDock>
    </Viewport>
  ),
};

// Moving would leave the title less than the middle, so it stays there.
export const LongBackLabelAndWaiting: Story = {
  name: "A long back label and changes waiting",
  render: () => (
    <Viewport width={300} height={140}>
      <TopDock>
        <TopBar
          title="Suggest a feature"
          backLabel="Voice and speech settings"
          waitingCount={12}
        />
      </TopDock>
    </Viewport>
  ),
};

export const ChangesWaitingStory: Story = {
  name: "Changes waiting",
  render: () => <ChangesWaiting />,
};

export const WaitingForTheServerStory: Story = {
  name: "Waiting for the server",
  render: () => <WaitingForTheServer />,
};

export const OutOfReachStory: Story = {
  name: "Out of reach",
  render: () => <OutOfReach />,
};

export const OnAMediumOrWideScreenStory: Story = {
  name: "On a medium or wide screen",
  render: () => <OnAMediumOrWideScreen />,
};

export const PressedAndFocusedStory: Story = {
  name: "Pressed and focused",
  parameters: pseudo,
  render: () => <PressedAndFocused />,
};

export const RoomyAndCompactStory: Story = {
  name: "Roomy and compact",
  render: () => <RoomyAndCompact />,
};

export const WhereGlassCannotBeBlurred: Story = {
  name: "Where glass cannot be blurred",
  render: () => <NoBlur />,
};

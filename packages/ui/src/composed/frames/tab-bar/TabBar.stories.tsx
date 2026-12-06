import {
  ChatCircle,
  ClockCounterClockwise,
  House,
  Sparkle,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type CSSProperties, type ReactNode, useState } from "react";
import { cx } from "../../../core/shared/hooks";
import { SaveBar, SaveDock, saveRoom } from "../save-bar/SaveBar";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { Cell } from "../../../core/story/stories";
import { Scrim, Surface } from "../../../core/surface/Surface";
import { Captioned, Viewport } from "../story/Viewport";
import { TabBar, type TabArea } from "./TabBar";

const meta: Meta<typeof TabBar> = {
  title: "Composed/Tab bar",
  component: TabBar,
};
export default meta;
type Story = StoryObj<typeof TabBar>;

const overview: TabArea = { key: "overview", label: "Overview", icon: House };
const juno: TabArea = { key: "juno", label: "Juno", icon: Sparkle };
const timeline: TabArea = {
  key: "timeline",
  label: "Timeline",
  icon: ClockCounterClockwise,
};
const chat: TabArea = { key: "chat", label: "Chat", icon: ChatCircle };
const four = [overview, juno, timeline, chat];

const arabic = [
  { ...overview, label: "الرئيسية" },
  { ...juno, label: "جونو" },
  { ...timeline, label: "الجدول" },
  { ...chat, label: "الدردشة" },
];

// The pointer states are stills from the pseudo-states addon.
const pseudo = {
  pseudo: {
    hover: [
      '[data-state="hover"] [data-tab="juno"]',
      '[data-state="hover-open"] [data-tab="overview"]',
    ],
    active: ['[data-state="active"] [data-tab="juno"]'],
    focusVisible: [
      '[data-state="focus"] [data-tab="juno"]',
      '[data-state="focus-all"] [data-tab="all"]',
    ],
  },
};

const settings: [string, boolean, boolean][] = [
  ["Wake word", true, false],
  ["Idle timers", true, true],
  ["Night dimming", false, true],
  ["Quiet hours", false, false],
  ["Weather", true, false],
  ["Charging screen", false, false],
  ["Night light", true, false],
  ["Timers aloud", false, false],
  ["Clock style", true, false],
];

// The screen behind the bar: a settings page that scrolls under it.
function Screen({
  height,
  dim,
  above,
  children,
}: {
  height: number;
  dim?: boolean;
  /** The bar stays above the dim layer, as in edit mode. */
  above?: boolean;
  children: ReactNode;
}) {
  return (
    <Viewport width={320} height={height}>
      <div className="mt-[-30px] px-3 pt-3">
        <Surface>
          {settings.map(([title, on, changed]) => (
            <Setting key={title} title={title} changed={changed}>
              <Toggle checked={on} />
            </Setting>
          ))}
        </Surface>
      </div>
      {dim ? <Scrim className="absolute inset-[0] z-[5]" /> : null}
      <div
        className={`absolute inset-x-2 bottom-3 ${above ? "z-[6]" : "z-[3]"}`}
      >
        {children}
      </div>
    </Viewport>
  );
}

function Bars({ children }: { children: ReactNode }) {
  return (
    <div className="flex w-full max-w-[340px] flex-col gap-[14px] [&_figure]:w-full">
      {children}
    </div>
  );
}

function Kinds() {
  return (
    <Bars>
      <Cell caption="The Overview is open">
        <TabBar areas={four} openKey="overview" />
      </Cell>
      <Cell caption="Another area is open">
        <TabBar areas={four} openKey="timeline" />
      </Cell>
      <Cell caption="A notification arrived while Chat is open: a dot on the Overview">
        <TabBar
          areas={[{ ...overview, dot: true }, juno, timeline, chat]}
          openKey="chat"
        />
      </Cell>
      <Cell caption="A count on the Timeline">
        <TabBar
          areas={[overview, juno, { ...timeline, count: 3 }, chat]}
          openKey="overview"
        />
      </Cell>
      <Cell caption="Two counts; a wider count grows to the side and pushes nothing">
        <TabBar
          areas={[
            overview,
            juno,
            { ...timeline, count: 12 },
            { ...chat, count: 4 },
          ]}
          openKey="overview"
        />
      </Cell>
      <Cell caption="A long name is cut with dots">
        <TabBar
          areas={[
            overview,
            juno,
            { ...timeline, label: "Timers and alarms" },
            chat,
          ]}
          openKey="overview"
        />
      </Cell>
    </Bars>
  );
}

// The bar as the person uses it: touching an area opens it and the line travels.
function Live() {
  const [openKey, setOpenKey] = useState("overview");
  return (
    <Bars>
      <Cell caption="Touch an area: the line stretches to it">
        <TabBar
          areas={four}
          openKey={openKey}
          onOpen={(area) => setOpenKey(area.key)}
        />
      </Cell>
    </Bars>
  );
}

function NarrowScreen() {
  return (
    <div className="flex flex-wrap items-start gap-4">
      <Captioned caption="Over scrolling content">
        <Screen height={400}>
          <TabBar areas={four} openKey="overview" />
        </Screen>
      </Captioned>
      <Captioned caption="With the dot on the Overview">
        <Screen height={400}>
          <TabBar
            areas={[{ ...overview, dot: true }, juno, timeline, chat]}
            openKey="chat"
          />
        </Screen>
      </Captioned>
    </div>
  );
}

function WithTheSaveBar() {
  return (
    <Captioned caption="Settings with two changes, both bars">
      <Viewport
        width={320}
        height={420}
        style={{ "--save-tabs": "74px" } as CSSProperties}
      >
        <div className={cx("mt-[-30px] px-3 pt-3", saveRoom)}>
          <Surface>
            {settings.map(([title, on, changed]) => (
              <Setting key={title} title={title} changed={changed}>
                <Toggle checked={on} />
              </Setting>
            ))}
          </Surface>
        </div>
        <div className="absolute inset-x-2 bottom-3 z-[3]">
          <TabBar areas={four} openKey="overview" />
        </div>
        <SaveDock aboveTabs tabsHeight={74}>
          <SaveBar changeCount={2} className="w-full" />
        </SaveDock>
      </Viewport>
    </Captioned>
  );
}

function ChangingTheBar() {
  return (
    <div className="flex flex-wrap items-start gap-4">
      <Captioned caption="Slot 3 chosen">
        <Screen height={470} dim above>
          <TabBar areas={four} editing chosenSlot={3} />
        </Screen>
      </Captioned>
      <Captioned caption="Slot 1 chosen">
        <Screen height={470} dim above>
          <TabBar areas={four} editing chosenSlot={1} />
        </Screen>
      </Captioned>
    </div>
  );
}

function DimmedUnderASheet() {
  return (
    <div className="flex flex-wrap items-start gap-4">
      <Captioned caption="The all-areas sheet is open: All is chosen">
        <Screen height={470} dim>
          <TabBar areas={four} allOpen />
        </Screen>
      </Captioned>
      <Captioned caption="Another sheet is open: the Overview is still on">
        <Screen height={470} dim>
          <TabBar areas={four} openKey="overview" />
        </Screen>
      </Captioned>
    </div>
  );
}

function RightToLeft() {
  return (
    <div dir="rtl" className="w-full max-w-[340px]">
      <div className="flex flex-col gap-[14px]">
        <Cell caption="Overview on, with a dot">
          <TabBar
            areas={[{ ...arabic[0], dot: true }, ...arabic.slice(1)]}
            openKey="overview"
            dir="rtl"
          />
        </Cell>
        <Cell caption="A count">
          <TabBar
            areas={[
              arabic[0],
              arabic[1],
              { ...arabic[2], count: 3 },
              arabic[3],
            ]}
            openKey="overview"
            dir="rtl"
          />
        </Cell>
        <Cell caption="Edit, slot 2 chosen">
          <TabBar areas={arabic} editing chosenSlot={2} dir="rtl" />
        </Cell>
        <Cell caption="All chosen">
          <TabBar areas={arabic} allOpen dir="rtl" />
        </Cell>
      </div>
    </div>
  );
}

function PressedAndFocused() {
  return (
    <Bars>
      <div data-state="hover">
        <Cell caption="Hover">
          <TabBar areas={four} openKey="overview" />
        </Cell>
      </div>
      <div data-state="active">
        <Cell caption="Pressed">
          <TabBar areas={four} openKey="overview" />
        </Cell>
      </div>
      <div data-state="focus">
        <Cell caption="Focus">
          <TabBar areas={four} openKey="overview" />
        </Cell>
      </div>
      <div data-state="hover-open">
        <Cell caption="The open one, hover">
          <TabBar areas={four} openKey="overview" />
        </Cell>
      </div>
      <div data-state="focus-all">
        <Cell caption="All, focus">
          <TabBar areas={four} openKey="overview" />
        </Cell>
      </div>
    </Bars>
  );
}

function RoomyAndCompact() {
  const bar = (
    <TabBar
      areas={[overview, juno, { ...timeline, count: 3 }, chat]}
      openKey="overview"
    />
  );
  return (
    <div className="flex flex-wrap gap-4">
      <Bars>
        <Cell caption="Roomy">{bar}</Cell>
      </Bars>
      <div className="compact w-full max-w-[340px]">
        <Cell caption="Compact">{bar}</Cell>
      </div>
    </div>
  );
}

function NoBlur() {
  return (
    <div className="flex flex-wrap items-start gap-4">
      <Captioned caption="No blur">
        <Screen height={300}>
          <TabBar areas={four} openKey="overview" fallback="no-blur" />
        </Screen>
      </Captioned>
      <Captioned caption="Solid">
        <Screen height={300}>
          <TabBar areas={four} openKey="overview" fallback="solid" />
        </Screen>
      </Captioned>
    </div>
  );
}

const sections: [string, ReactNode][] = [
  ["Kinds", <Kinds key="kinds" />],
  ["On a narrow screen", <NarrowScreen key="narrow" />],
  ["With the save bar above it", <WithTheSaveBar key="save" />],
  ["Changing the bar", <ChangingTheBar key="change" />],
  ["Dimmed under a sheet", <DimmedUnderASheet key="dim" />],
  ["Right to left", <RightToLeft key="rtl" />],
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

export const KindsOfTheBar: Story = {
  name: "Kinds",
  render: () => (
    <div className="flex flex-col gap-6">
      <Kinds />
      <Live />
    </div>
  ),
};

export const OnANarrowScreen: Story = {
  name: "On a narrow screen",
  render: () => <NarrowScreen />,
};

export const WithTheSaveBarStory: Story = {
  name: "With the save bar above it",
  render: () => <WithTheSaveBar />,
};

export const ChangingTheBarStory: Story = {
  name: "Changing the bar",
  render: () => <ChangingTheBar />,
};

export const DimmedUnderASheetStory: Story = {
  name: "Dimmed under a sheet",
  render: () => <DimmedUnderASheet />,
};

export const RightToLeftStory: Story = {
  name: "Right to left",
  render: () => <RightToLeft />,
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

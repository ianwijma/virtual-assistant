import {
  Alarm,
  Bell,
  ListChecks,
  ShieldCheck,
  Timer,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { Character } from "../../../core/avatar/Avatar";
import { Icon } from "../../../core/icon/Icon";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, Cells, Wallpaper } from "../../../core/story/stories";
import { StandInCallSheet } from "../conversation/StandInCard";
import {
  type GlanceBarProps,
  IdleShelf,
  type IdleShelfProps,
  type RoomLight,
} from "./IdleShelf";

const meta: Meta<typeof IdleShelf> = {
  title: "Composed/Idle shelf",
  component: IdleShelf,
};
export default meta;
type Story = StoryObj<typeof IdleShelf>;

const pasta: GlanceBarProps = {
  icon: <Icon icon={Timer} />,
  title: "Pasta",
  description: "Timer",
  time: "12:40",
};
const approval: GlanceBarProps = {
  icon: <Icon icon={ShieldCheck} />,
  title: "Approval",
  description: "Guest wifi",
  kind: "urgent",
};
const shopping: GlanceBarProps = {
  icon: <Icon icon={ListChecks} />,
  title: "Shopping",
  description: "6 items",
};
const alarm: GlanceBarProps = {
  icon: <Icon icon={Alarm} />,
  title: "07:00",
  description: "Alarm, tomorrow",
};
const ringing: GlanceBarProps = {
  icon: <Icon icon={Timer} />,
  title: "Pasta",
  description: "Time is up",
  kind: "ringing",
};
const parcel: GlanceBarProps = {
  icon: <Icon icon={Bell} />,
  title: "Parcel",
  description: "At the door",
  kind: "urgent",
};

const assistants = [{ name: "Juno" }, { name: "Alex" }, { name: "Sam" }];
const dots = (count: number) => assistants.slice(0, count);

// The photo stand-in, as wide as a tablet's foot. The shelf is placed as the client does.
function Slice({
  height = 130,
  children,
}: {
  height?: number;
  children: React.ReactNode;
}) {
  return (
    <Wallpaper
      className="relative flex-none overflow-hidden rounded-lg border border-line"
      style={{ width: 1024, height }}
    >
      {children}
    </Wallpaper>
  );
}

function Docked(props: IdleShelfProps) {
  return (
    <IdleShelf
      style={{
        position: "absolute",
        right: "var(--s-3)",
        bottom: "var(--s-3)",
        left: "var(--s-3)",
      }}
      {...props}
    />
  );
}

// A small shelf of its own, to show one bar at the width of the page's cells.
function Bar({ bar, state }: { bar: GlanceBarProps; state?: string }) {
  return (
    <Wallpaper className="rounded-lg p-4">
      <IdleShelf
        className="w-[280px]"
        stand={false}
        bars={[{ ...bar, "data-state": state } as GlanceBarProps]}
      />
    </Wallpaper>
  );
}

export const OneTwoAndThreeBars: Story = {
  name: "One, two and three bars",
  render: () => (
    <div className="flex flex-col gap-3">
      <Cell caption="One bar">
        <Slice>
          <Docked bars={[pasta]} />
        </Slice>
      </Cell>
      <Cell caption="Two bars">
        <Slice>
          <Docked
            assistants={dots(2)}
            bars={[pasta, approval]}
            activeAssistant={0}
          />
        </Slice>
      </Cell>
      <Cell caption="Three bars: a timer, an urgent item and a list">
        <Slice>
          <Docked
            assistants={dots(3)}
            bars={[pasta, approval, shopping]}
            activeAssistant={0}
          />
        </Slice>
      </Cell>
    </div>
  ),
};

export const KindsOfBar: Story = {
  name: "Kinds of bar",
  render: () => (
    <Cells align="top">
      <Cell caption="Alarm">
        <Bar bar={alarm} />
      </Cell>
      <Cell caption="Running timer (counting)">
        <Bar bar={pasta} />
      </Cell>
      <Cell caption="Ringing: the one time Stop shows">
        <Bar bar={ringing} />
      </Cell>
      <Cell caption="Urgent: an approval">
        <Bar bar={approval} />
      </Cell>
      <Cell caption="Urgent: a notification">
        <Bar bar={parcel} />
      </Cell>
      <Cell caption="List (chosen for this tablet)">
        <Bar bar={shopping} />
      </Cell>
      <Cell caption="Pinned: the same, no mark">
        <Bar bar={shopping} />
      </Cell>
    </Cells>
  ),
};

export const WaitingToSendAndTouch: Story = {
  name: "Waiting to send, and touch",
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="pressed"]'],
    },
  },
  render: () => (
    <Cells align="top">
      <Cell caption="Rest">
        <Bar bar={shopping} />
      </Cell>
      <Cell caption="Pointed at">
        <Bar bar={shopping} state="hover" />
      </Cell>
      <Cell caption="Pressed">
        <Bar bar={shopping} state="pressed" />
      </Cell>
      <Cell caption="Focus">
        <FocusBar />
      </Cell>
      <Cell caption="Its sheet is open">
        <Bar bar={{ ...shopping, lifted: true }} />
      </Cell>
      <Cell caption="Waiting to send">
        <Bar bar={{ ...shopping, waiting: true }} />
      </Cell>
    </Cells>
  ),
};

// The keyboard focus is put on the bar's button once it is shown.
function FocusBar() {
  return (
    <div
      ref={(box) =>
        box?.querySelector<HTMLElement>("button:not(:disabled)")?.focus()
      }
    >
      <Bar bar={shopping} />
    </div>
  );
}

export const DotsForSeveralAssistants: Story = {
  name: "The dots for several assistants",
  render: () => (
    <Cells align="top">
      <Cell caption="One assistant: no dots">
        <Wallpaper className="rounded-lg p-4">
          <IdleShelf className="w-[216px]" assistants={dots(1)} />
        </Wallpaper>
      </Cell>
      <Cell caption="Two, the first shown">
        <Wallpaper className="rounded-lg p-4">
          <IdleShelf className="w-[216px]" assistants={dots(2)} />
        </Wallpaper>
      </Cell>
      <Cell caption="Three, the second shown">
        <Wallpaper className="rounded-lg p-4">
          <IdleShelf
            className="w-[216px]"
            assistants={dots(3)}
            activeAssistant={1}
          />
        </Wallpaper>
      </Cell>
      <Cell caption="Three, a touch on the third">
        <Wallpaper className="rounded-lg p-4">
          <Pick />
        </Wallpaper>
      </Cell>
    </Cells>
  ),
};

// A shelf whose dots really switch: touch one.
function Pick() {
  const [active, setActive] = useState(1);
  return (
    <IdleShelf
      className="w-[216px]"
      assistants={dots(3)}
      activeAssistant={active}
      onSelectAssistant={setActive}
    />
  );
}

const allBars = [pasta, approval, shopping];

// A stand-in for the clock and the figure of the idle screen. Only for these stories.
function IdleScreen({
  room,
  zoom,
  figure,
  sheet,
}: {
  room: RoomLight;
  zoom: number;
  figure?: boolean;
  /** A bar was touched: its sheet is open over the dimmed screen. */
  sheet?: boolean;
}) {
  const night = room === "night" || room === "dark";
  return (
    <Wallpaper
      className="relative flex-none overflow-hidden rounded-lg border border-line"
      style={{ width: 1280, height: 800, zoom }}
    >
      <div
        style={{
          position: "absolute",
          inset: 0,
          background: "#000",
          opacity: { day: 0, dusk: 0.35, night: 0.6, dark: 1 }[room],
        }}
      />
      <div
        className={night ? "text-[#F2F4F7]" : "text-text"}
        style={{
          position: "absolute",
          top: "var(--s-6)",
          left: "var(--s-8)",
          lineHeight: 1,
        }}
      >
        <div className="[font-weight:600] text-[160px] tabular-nums tracking-[-0.03em]">
          9:41
        </div>
        <div className="type-display" style={{ marginTop: "var(--s-2)" }}>
          Saturday 28 November
        </div>
      </div>
      {figure ? (
        <div
          style={{
            position: "absolute",
            bottom: 96,
            left: "var(--s-6)",
          }}
        >
          <Character size={192} />
        </div>
      ) : null}
      <Docked
        room={room}
        assistants={dots(3)}
        activeAssistant={0}
        bars={
          sheet ? [{ ...pasta, lifted: true }, approval, shopping] : allBars
        }
      />
      {sheet ? <StandInCallSheet centered time="12:40" /> : null}
    </Wallpaper>
  );
}

export const DarkeningAtNight: Story = {
  name: "Darkening at night",
  render: () => (
    <Cells align="top">
      <Cell caption="1. Day">
        <IdleScreen room="day" zoom={0.38} figure />
      </Cell>
      <Cell caption="2. Dusk: photo dimmed">
        <IdleScreen room="dusk" zoom={0.38} figure />
      </Cell>
      <Cell caption="3. Night: figure asleep (the longest it goes, if set so)">
        <IdleScreen room="night" zoom={0.38} figure />
      </Cell>
      <Cell caption="4. Dark: only the clock">
        <IdleScreen room="dark" zoom={0.38} />
      </Cell>
    </Cells>
  ),
};

export const InTheIdleScreen: Story = {
  name: "In the idle screen",
  render: () => (
    <Cell caption="Stand-in clock and figure">
      <IdleScreen room="day" zoom={0.8} figure />
    </Cell>
  ),
};

export const ATouchOpensTheSheet: Story = {
  name: "A touch opens the sheet",
  render: () => (
    <Cell caption="Stand-in clock and figure">
      <IdleScreen room="day" zoom={0.8} figure sheet />
    </Cell>
  ),
};

export const TheShapeOfAGlanceBar: Story = {
  name: "The shape of a glance bar",
  render: () => (
    <Cell caption="The card, compact and flat">
      <Wallpaper className="rounded-lg p-4">
        <IdleShelf
          className="w-[560px]"
          stand={false}
          bars={[pasta, shopping]}
        />
      </Wallpaper>
    </Cell>
  ),
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Wallpaper
        className="relative overflow-hidden rounded-lg"
        style={{ width: 1280, height: 110, zoom: 0.38 }}
      >
        <Docked assistants={dots(3)} bars={allBars} />
      </Wallpaper>
    </StoryGrid>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <Slice>
      <Docked
        fallback="no-blur"
        assistants={dots(3)}
        bars={[pasta, approval, shopping]}
      />
    </Slice>
  ),
};

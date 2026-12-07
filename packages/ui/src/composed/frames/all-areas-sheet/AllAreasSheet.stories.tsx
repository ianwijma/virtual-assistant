import {
  Bell,
  ChatCircle,
  ClipboardText,
  ClockCounterClockwise,
  Desktop,
  DeviceMobile,
  Gear,
  House,
  ImageSquare,
  ListChecks,
  Microphone,
  Sparkle,
  Timer,
  Users,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Cell, Cells } from "../../../core/story/stories";
import { Surface } from "../../../core/surface/Surface";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { TabBar, type TabArea } from "../tab-bar/TabBar";
import { Stage, Viewport } from "../story/Viewport";
import { stillStates } from "../story/stillStates";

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
import { AllAreasSheet, AllAreasTile } from "./AllAreasSheet";

const meta: Meta<typeof AllAreasSheet> = {
  title: "Composed/All-areas sheet",
  component: AllAreasSheet,
  decorators: [stillStates],
};
export default meta;
type Story = StoryObj<typeof AllAreasSheet>;

const overview: TabArea = { key: "overview", label: "Overview", icon: House };
const juno: TabArea = { key: "juno", label: "Juno", icon: Sparkle };
const timeline: TabArea = {
  key: "timeline",
  label: "Timeline",
  icon: ClockCounterClockwise,
};
const chat: TabArea = { key: "chat", label: "Chat", icon: ChatCircle };
const lists: TabArea = { key: "lists", label: "Lists", icon: ListChecks };
const clipboard: TabArea = {
  key: "clipboard",
  label: "Clipboard",
  icon: ClipboardText,
};
const timers: TabArea = { key: "timers", label: "Timers", icon: Timer };
const alerts: TabArea = { key: "alerts", label: "Alerts", icon: Bell };
const devices: TabArea = {
  key: "devices",
  label: "Devices",
  icon: DeviceMobile,
};
const more: TabArea[] = [
  { key: "people", label: "People", icon: Users },
  { key: "voice", label: "Voice", icon: Microphone },
  { key: "pictures", label: "Pictures", icon: ImageSquare },
  { key: "displays", label: "Displays", icon: Desktop },
  { key: "settings", label: "Settings", icon: Gear },
];

const barAreas = [overview, juno, timeline, chat];
const barKeys = barAreas.map((area) => area.key);
const rest = [lists, clipboard, timers, alerts, devices];

const nine = [
  overview,
  juno,
  { ...timeline, count: 3 },
  chat,
  lists,
  clipboard,
  { ...timers, count: 1 },
  alerts,
  devices,
];
const nineCounted = [
  overview,
  juno,
  timeline,
  { ...chat, count: 12 },
  lists,
  clipboard,
  timers,
  { ...alerts, count: 4 },
  devices,
];
const nineCalm = [...barAreas, ...rest];
// The fallback and density frames show the Timeline count of 3.
const nineWithCount = nineCalm.map((area) =>
  area.key === "timeline" ? { ...area, count: 3 } : area,
);
const fourteen = [...nine, ...more];

const settings: [string, boolean][] = [
  ["Wake word", true],
  ["Idle timers", true],
  ["Night dimming", false],
  ["Quiet hours", false],
  ["Weather", true],
  ["Charging screen", false],
  ["Night light", true],
  ["Timers aloud", false],
  ["Clock style", true],
];

const noBlur =
  "[&>[aria-hidden]]:backdrop-filter-none! [&_[role=dialog]]:bg-glass-solid! [&_[role=dialog]]:backdrop-filter-none!";

// The screen: a settings page, the bar at its foot and the sheet over both.
// In edit mode the bar stays above the dimmed layer.
function Screen({
  height,
  compact,
  bar,
  editing,
  scrolledToEnd,
  fallback,
  children,
}: {
  height: number;
  compact?: boolean;
  bar: ReactNode;
  editing?: boolean;
  scrolledToEnd?: boolean;
  fallback?: boolean;
  children: (layerClass: string | undefined) => ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  // The sheet's scroll region scrolls only once it has measured that it
  // overflows (it then gains `overflow-y-auto`); it is moved to the end then.
  useEffect(() => {
    if (!scrolledToEnd) return;
    const scroller = box.current?.querySelector<HTMLElement>(
      "[data-sheet-scroll]",
    );
    if (!scroller) return;
    const toEnd = () => {
      if (!scroller.classList.contains("overflow-y-auto")) return false;
      scroller.scrollTop = scroller.scrollHeight;
      return true;
    };
    if (toEnd()) return;
    const watch = new MutationObserver(() => {
      if (toEnd()) watch.disconnect();
    });
    watch.observe(scroller, { attributes: true, attributeFilter: ["class"] });
    return () => watch.disconnect();
  }, [scrolledToEnd]);
  return (
    <Viewport width={320} height={height} className={compact ? "compact" : ""}>
      <div ref={box} className="contents">
        <div className="mt-[-30px] px-3 pt-3">
          <Surface>
            {settings.map(([title, on]) => (
              <Setting key={title} title={title}>
                <Toggle checked={on} />
              </Setting>
            ))}
          </Surface>
        </div>
        <div
          className={`absolute inset-x-2 bottom-3 ${editing ? "z-[6]" : "z-[3]"}`}
        >
          {bar}
        </div>
        {children(fallback ? noBlur : undefined)}
      </div>
    </Viewport>
  );
}

function Browsing({
  areas,
  height = 470,
  compact,
  scrolledToEnd,
  fallback,
}: {
  areas: TabArea[];
  height?: number;
  compact?: boolean;
  scrolledToEnd?: boolean;
  fallback?: boolean;
}) {
  return (
    <Screen
      height={height}
      compact={compact}
      scrolledToEnd={scrolledToEnd}
      fallback={fallback}
      bar={
        <TabBar
          areas={barAreas}
          allOpen
          fallback={fallback ? "no-blur" : undefined}
        />
      }
    >
      {(layerClass) => (
        <AllAreasSheet
          still
          areas={areas}
          barKeys={barKeys}
          onClose={() => undefined}
          className={layerClass}
        />
      )}
    </Screen>
  );
}

function Changing({
  areas,
  slot,
  height = 470,
  scrolledToEnd,
}: {
  areas: TabArea[];
  slot: number;
  height?: number;
  scrolledToEnd?: boolean;
}) {
  return (
    <Screen
      height={height}
      editing
      scrolledToEnd={scrolledToEnd}
      bar={<TabBar areas={barAreas} editing chosenSlot={slot} />}
    >
      {() => (
        <AllAreasSheet
          still
          areas={areas}
          barKeys={barKeys}
          editing
          chosenSlot={slot}
          chosenKey={barAreas[slot - 1].key}
        />
      )}
    </Screen>
  );
}

function Kinds() {
  return (
    <Stage ground="bare">
      <div className="flex flex-wrap items-start gap-4">
        <Captioned caption="Nine areas, a count on the Timeline and the Timers">
          <Browsing areas={nine} />
        </Captioned>
        <Captioned caption="Counts grow to the side; a count of 12 pushes nothing">
          <Browsing areas={nineCounted} />
        </Captioned>
      </div>
    </Stage>
  );
}

function ChangingTheBar() {
  return (
    <Stage ground="bare">
      <div className="flex flex-wrap items-start gap-4">
        <Captioned caption="Slot 3 chosen: the Timeline has the ring">
          <Changing areas={nineCalm} slot={3} />
        </Captioned>
        <Captioned caption="Slot 1 chosen: the Overview has the ring">
          <Changing areas={nineCalm} slot={1} />
        </Captioned>
      </div>
    </Stage>
  );
}

function ManyAreas() {
  return (
    <Stage ground="bare">
      <div className="flex flex-wrap items-start gap-4">
        <Captioned caption="Fourteen areas: the lower row fades">
          <Browsing areas={fourteen} />
        </Captioned>
        <Captioned caption="Scrolled to the end: no fade, the last row in full">
          <Browsing areas={fourteen} scrolledToEnd />
        </Captioned>
        <Captioned caption="Edit mode scrolls too">
          <Changing areas={fourteen} slot={4} height={380} />
        </Captioned>
      </div>
    </Stage>
  );
}

function ATile() {
  return (
    <Stage ground="thick">
      <TileRow />
    </Stage>
  );
}

function TileRow() {
  return (
    <Cells align="top" centred>
      <Cell caption="Not on the bar">
        <AllAreasTile area={clipboard} />
      </Cell>
      <Cell caption="On the bar">
        <AllAreasTile area={overview} onBar />
      </Cell>
      <Cell caption="With a count">
        <AllAreasTile area={{ ...timeline, count: 3 }} onBar />
      </Cell>
      <Cell caption="Chosen in edit mode">
        <AllAreasTile area={juno} onBar chosen />
      </Cell>
      <div data-state="hover">
        <Cell caption="Hover">
          <AllAreasTile area={clipboard} />
        </Cell>
      </div>
      <div data-state="active">
        <Cell caption="Pressed">
          <AllAreasTile area={clipboard} className="opacity-70" />
        </Cell>
      </div>
      <div data-state="focus">
        <Cell caption="Focus">
          <AllAreasTile area={clipboard} />
        </Cell>
      </div>
      <Cell caption="A long name is cut">
        <AllAreasTile
          area={{ ...lists, label: "Shopping and errands" }}
          className="w-16"
        />
      </Cell>
    </Cells>
  );
}

function NoBlur() {
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <Captioned caption="No blur">
          <Browsing areas={nineWithCount} fallback />
        </Captioned>
      </Stage>
      <Stage ground="bare">
        <Captioned caption="Solid">
          <Browsing areas={nineWithCount} />
        </Captioned>
      </Stage>
    </div>
  );
}

function Compact() {
  return (
    <Stage ground="bare">
      <Captioned caption="Compact">
        <Browsing areas={nineWithCount} height={420} compact />
      </Captioned>
    </Stage>
  );
}

// The sheet as the person uses it: Edit, a tile, Done; the X closes.
function Live() {
  // Closed at rest: an open sheet takes focus, and nothing should be ringed
  // before the person touches All.
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState(false);
  const [slots, setSlots] = useState<TabArea[]>(barAreas);
  const [slot, setSlot] = useState(1);
  const [openKey, setOpenKey] = useState("overview");
  const all = [...barAreas, ...rest];
  const keys = slots.map((area) => area.key);
  return (
    <Stage ground="bare">
      <LiveScreen
        openKey={openKey}
        setOpenKey={setOpenKey}
        open={open}
        editing={editing}
        slots={slots}
        slot={slot}
        all={all}
        keys={keys}
        setOpen={setOpen}
        setEditing={setEditing}
        setSlots={setSlots}
        setSlot={setSlot}
      />
    </Stage>
  );
}

function LiveScreen({
  openKey,
  setOpenKey,
  open,
  editing,
  slots,
  slot,
  all,
  keys,
  setOpen,
  setEditing,
  setSlots,
  setSlot,
}: {
  openKey: string;
  setOpenKey: (value: string) => void;
  open: boolean;
  editing: boolean;
  slots: TabArea[];
  slot: number;
  all: TabArea[];
  keys: string[];
  setOpen: (value: boolean) => void;
  setEditing: (value: boolean) => void;
  setSlots: (value: TabArea[]) => void;
  setSlot: (value: number) => void;
}) {
  // The All button is what the sheet grows out of and shrinks back into.
  const [opener, setOpener] = useState<HTMLElement | null>(null);
  useEffect(() => {
    setOpener(
      document.querySelector<HTMLElement>('[data-live-bar] [data-tab="all"]'),
    );
  }, []);
  return (
    <Captioned caption="Touch All, Edit, a slot and a tile">
      <Screen
        height={470}
        editing={editing}
        bar={
          <TabBar
            data-live-bar=""
            areas={slots}
            allOpen={open}
            openKey={openKey}
            editing={editing}
            chosenSlot={slot}
            onChooseSlot={setSlot}
            onOpenAll={() => setOpen(true)}
          />
        }
      >
        {() => (
          <AllAreasSheet
            open={open}
            origin={opener}
            areas={all}
            barKeys={keys}
            editing={editing}
            chosenSlot={slot}
            chosenKey={slots[slot - 1].key}
            onClose={() => setOpen(false)}
            onEdit={() => setEditing(true)}
            onDone={() => setEditing(false)}
            onChoose={(area) => {
              if (!editing) {
                // Browsing: the tile opens its area and the sheet goes.
                setOpenKey(area.key);
                setOpen(false);
                return;
              }
              if (keys.includes(area.key)) return;
              setSlots(slots.map((s, i) => (i === slot - 1 ? area : s)));
            }}
          />
        )}
      </Screen>
    </Captioned>
  );
}

const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"] [data-tile]'],
    active: ['[data-state="active"] [data-tile]'],
    focusVisible: ['[data-state="focus"] [data-tile]'],
  },
};

const sections: [string, ReactNode][] = [
  ["Kinds", <Kinds key="kinds" />],
  ["Changing the bar", <ChangingTheBar key="change" />],
  ["Many areas", <ManyAreas key="many" />],
  ["A tile", <ATile key="tile" />],
  ["Where glass cannot be blurred", <NoBlur key="blur" />],
  ["Compact", <Compact key="compact" />],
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

export const KindsStory: Story = {
  name: "Kinds",
  render: () => <Kinds />,
};

// Not on the approved page: the sheet to touch, for trying it by hand.
export const LiveSheet: Story = {
  name: "Live",
  render: () => <Live />,
};

export const ChangingTheBarStory: Story = {
  name: "Changing the bar",
  render: () => <ChangingTheBar />,
};

export const ManyAreasStory: Story = {
  name: "Many areas",
  render: () => <ManyAreas />,
};

export const ATileStory: Story = {
  name: "A tile",
  parameters: pseudo,
  render: () => <ATile />,
};

export const WhereGlassCannotBeBlurred: Story = {
  name: "Where glass cannot be blurred",
  render: () => <NoBlur />,
};

export const CompactStory: Story = {
  name: "Compact",
  render: () => <Compact />,
};

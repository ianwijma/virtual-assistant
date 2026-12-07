import {
  Bell,
  Clipboard as ClipboardIcon,
  ClipboardText,
  ClockCounterClockwise,
  CloudSlash,
  Devices,
  EnvelopeSimple,
  Gear,
  Hourglass,
  Image as ImageIcon,
  Link as LinkIcon,
  ListChecks,
  Moon,
  Sparkle,
  SquaresFour,
  Timer,
  X,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useEffect, useRef } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Banner } from "../../../core/banner/Banner";
import { Button } from "../../../core/button/Button";
import { Chip, ChipRow, ChoiceChip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { Hint } from "../../../core/key/Key";
import { Search } from "../../../core/search/Search";
import { Cell, Cells, Wallpaper } from "../../../core/story/stories";
import { Glass } from "../../../core/surface/Surface";
import { type LauncherResultGroup, LauncherResults } from "./LauncherResults";

const meta: Meta<typeof LauncherResults> = {
  title: "Tools/Launcher Results",
  component: LauncherResults,
};
export default meta;
type Story = StoryObj<typeof LauncherResults>;

// ---- Stand-ins. The head, the foot, the banner and the sheet are other
// components; the window is a screen of its own. Simple boxes here.

type WindowProps = {
  width?: number;
  height?: number;
  fallback?: "no-blur";
  children: ReactNode;
};

function Window({ width = 440, height, fallback, children }: WindowProps) {
  return (
    <Glass
      thick
      fallback={fallback}
      className="relative flex max-w-full flex-none flex-col overflow-hidden"
      style={{ width, height }}
    >
      {children}
    </Glass>
  );
}

const areas = [
  { name: "Clipboard", icon: ClipboardIcon },
  { name: "Timers", icon: Timer },
  { name: "Lists", icon: ListChecks },
  { name: "Notifications", icon: Bell },
];

// Stand-in for the launcher head: the search line and the five area chips.
function Head({
  typed,
  placeholder,
  open,
}: {
  typed?: string;
  placeholder?: string;
  open?: string;
}) {
  return (
    <div className="flex flex-none flex-col border-line border-b border-solid">
      <Search
        launcher
        readOnly
        defaultValue={typed}
        placeholder={placeholder ?? "Search commands, views and clipboard"}
      />
      <ChipRow className="px-2! pt-1! pb-2!">
        {areas.map((area) => (
          <ChoiceChip
            key={area.name}
            chosen={open === area.name}
            icon={<Icon icon={area.icon} small />}
            className="flex-auto! gap-[calc(var(--s-1)/2)]! px-1!"
          >
            {area.name}
          </ChoiceChip>
        ))}
        <ChoiceChip
          icon={<Icon icon={SquaresFour} small />}
          className="flex-none! gap-[calc(var(--s-1)/2)]! px-2!"
        >
          All
        </ChoiceChip>
      </ChipRow>
    </div>
  );
}

// Stand-in for the launcher foot: the person, a waiting count, the hints.
function Foot({
  hints,
  waiting,
}: {
  hints: { keys: string | string[]; word: string }[];
  waiting?: boolean;
}) {
  return (
    <div className="flex min-h-control flex-none items-center gap-3 border-line border-t border-solid px-pad">
      <span className="type-label flex items-center gap-2 [font-weight:600]">
        <Avatar size={24} className="accent-tide" name="Alex">
          A
        </Avatar>
        Alex
      </span>
      {waiting ? (
        <Chip kind="warning" className="normal-case tracking-[0]!">
          <CloudSlash />
          <b>3</b>
          waiting
        </Chip>
      ) : null}
      <div className="flex flex-1 justify-end gap-4">
        {hints.map((hint) => (
          <Hint key={hint.word} keys={hint.keys}>
            {hint.word}
          </Hint>
        ))}
      </div>
    </div>
  );
}

const openMore = [
  { keys: "↵", word: "Open" },
  { keys: ["Ctrl", "K"], word: "More" },
  { keys: "Esc", word: "Close" },
];

function Banners() {
  return (
    <Banner
      kind="warning"
      action={<Button size="small">Try again</Button>}
      className="flex-none"
    >
      Home cannot be reached. Copy from 14:02.
    </Banner>
  );
}

function Stage({ children }: { children: ReactNode }) {
  return (
    <Wallpaper className="rounded-xl p-6">
      <Cells align="top">{children}</Cells>
    </Wallpaper>
  );
}

// ---- The rows of the page. Titles and words as on the page. The assistant's
// rows show the Sparkle icon, not a drawn figure (decision 835).

const runningNow: LauncherResultGroup = {
  label: "Running now",
  rows: [
    {
      id: "pasta-timer",
      icon: Timer,
      title: "Pasta timer",
      description: "Ends at 18:40",
      time: "07:12",
    },
    {
      id: "call",
      icon: Sparkle,
      title: "Call with Juno",
      description: "In progress",
      time: "02:41",
    },
  ],
};

const allActions: LauncherResultGroup = {
  label: "All actions, most used first",
  rows: [
    {
      id: "clipboard",
      icon: ClipboardIcon,
      title: "Clipboard history",
      keys: ["Ctrl", "Shift", "V"],
    },
    { id: "talk", icon: Sparkle, title: "Talk to Juno" },
    {
      id: "set-timer",
      icon: Timer,
      title: "Set a timer",
      description: "Start a countdown",
      keys: ["Ctrl", "Shift", "T"],
    },
    {
      id: "open-list",
      icon: ListChecks,
      title: "Open a list",
      description: "Shopping, packing",
    },
    { id: "settings", icon: Gear, title: "Settings", keys: ["Ctrl", ","] },
    { id: "notifications", icon: Bell, title: "Notifications" },
  ],
};

const beforeTyping: LauncherResultGroup[] = [runningNow, allActions];

const typedActions: LauncherResultGroup = {
  label: "Actions",
  rows: [
    {
      id: "set-timer",
      icon: Timer,
      title: "Set a timer",
      description: "Start a countdown",
    },
    { id: "talk-with", icon: Sparkle, title: "Talk to Juno with “tim”" },
  ],
};

const typedViews: LauncherResultGroup = {
  label: "Views",
  rows: [
    { id: "timers", icon: Timer, title: "Timers", description: "1 running" },
    { id: "timeline", icon: ClockCounterClockwise, title: "Timeline" },
  ],
};

const typed: LauncherResultGroup[] = [typedActions, typedViews];

const moving: LauncherResultGroup[] = [
  {
    label: "Actions",
    rows: [
      {
        id: "set-timer",
        icon: Timer,
        title: "Set a timer",
        description: "Start a countdown",
      },
      {
        id: "times-copied",
        icon: ClipboardIcon,
        title: "Show times copied",
        description: "Clipboard",
      },
      {
        id: "ring",
        icon: Bell,
        title: "Ring at the set time",
        description: "Reminders",
      },
      {
        id: "timeline",
        icon: ClockCounterClockwise,
        title: "Timeline",
        description: "Everything today",
      },
    ],
  },
];

const fourGroups: LauncherResultGroup[] = [
  {
    label: "Actions",
    rows: [
      { id: "set-timer", icon: Timer, title: "Set a timer" },
      {
        id: "open-list",
        icon: ListChecks,
        title: "Open a list",
        description: "Shopping, packing",
      },
    ],
  },
  {
    label: "Views",
    rows: [
      { id: "timeline", icon: ClockCounterClockwise, title: "Timeline" },
      { id: "timers", icon: Timer, title: "Timers", description: "1 running" },
    ],
  },
  {
    label: "Clipboard",
    rows: [
      {
        id: "meeting",
        icon: ClipboardText,
        title: "Meeting moved to 15:00",
        description: "2 m",
      },
    ],
  },
  {
    label: "Notifications",
    rows: [
      {
        id: "dentist",
        icon: Bell,
        title: "Call the dentist",
        description: "Snoozed until 08:00",
      },
    ],
  },
];

const needsAttention: LauncherResultGroup[] = [
  {
    label: "Needs attention",
    rows: [
      {
        id: "milk",
        icon: Sparkle,
        title: "Juno asks: add milk to the list?",
        age: "now",
      },
      {
        id: "email",
        icon: EnvelopeSimple,
        title: "New email from Jo: Saturday plans",
        age: "2 m",
      },
      { id: "dentist", icon: Bell, title: "Call the dentist", age: "08:00" },
    ],
  },
  {
    label: "Being worked on",
    rows: [
      {
        id: "table",
        icon: Hourglass,
        title: "Juno is booking the table for Saturday",
        age: "3 m",
      },
    ],
  },
];

const longTitles: LauncherResultGroup[] = [
  {
    rows: [
      {
        id: "move",
        icon: Bell,
        title:
          "Move the dentist appointment from Thursday to the following Monday afternoon",
        description: "Reminder, snoozed until tomorrow morning",
      },
      {
        id: "meeting",
        icon: ClipboardText,
        title:
          "Meeting moved to 15:00, room 3, and bring the printed plan for the whole group",
        description: "Copied from Firefox 4 minutes ago",
        keys: ["Ctrl", "Shift", "V"],
      },
      {
        id: "shopping",
        icon: ListChecks,
        title: "Shopping",
        description:
          "Milk, eggs, bread, basil, pasta, parmesan, tomatoes, lemons, oat drink for Sam",
      },
    ],
  },
];

const scrolling: LauncherResultGroup[] = [
  {
    label: "Running now",
    rows: [
      {
        id: "pasta-timer",
        icon: Timer,
        title: "Pasta timer",
        description: "Ends at 18:40",
        time: "07:12",
      },
    ],
  },
  {
    label: "All actions, most used first",
    rows: [
      {
        id: "clipboard",
        icon: ClipboardIcon,
        title: "Clipboard history",
        keys: ["Ctrl", "Shift", "V"],
      },
      { id: "talk", icon: Sparkle, title: "Talk to Juno" },
      {
        id: "set-timer",
        icon: Timer,
        title: "Set a timer",
        description: "Start a countdown",
      },
      { id: "open-list", icon: ListChecks, title: "Open a list" },
      { id: "settings", icon: Gear, title: "Settings" },
      { id: "notifications", icon: Bell, title: "Notifications" },
      { id: "timeline", icon: ClockCounterClockwise, title: "Timeline" },
      { id: "send", icon: Devices, title: "Send to a device" },
      { id: "dnd", icon: Moon, title: "Do not disturb" },
    ],
  },
];

const askJuno: LauncherResultGroup[] = [
  {
    rows: [{ id: "ask", icon: Sparkle, title: "Ask Juno “zxq”" }],
  },
];

const askJunoOff: LauncherResultGroup[] = [
  {
    rows: [
      {
        id: "ask",
        icon: Sparkle,
        title: "Ask Juno “zxq”",
        description: "Needs home",
        disabled: true,
      },
    ],
  },
];

const pastaRow = (time: string): LauncherResultGroup[] => [
  {
    label: "Running now",
    rows: [
      {
        id: "pasta-timer",
        icon: Timer,
        title: "Pasta timer",
        description: "Ends at 18:40",
        time,
      },
    ],
  },
];

const clipboardGroups: LauncherResultGroup[] = [
  {
    label: "Pinned",
    rows: [
      {
        id: "street",
        icon: ClipboardText,
        title: "12 Rowan Street, flat 4",
        pinned: true,
      },
    ],
  },
  {
    label: "Today",
    rows: [
      {
        id: "meeting",
        icon: ClipboardText,
        title: "Meeting moved to 15:00, room 3",
      },
      {
        id: "recipe",
        icon: LinkIcon,
        title: "https://example.com/recipes/pasta-al-limone",
        age: "4 m",
      },
      { id: "shot", icon: ImageIcon, title: "Screenshot 14:02", age: "9 m" },
      {
        id: "order",
        icon: ClipboardText,
        title: "Order 48213 has shipped",
        age: "1 h",
      },
    ],
  },
];

const List = LauncherResults;

export const BeforeAnythingIsTyped: Story = {
  name: "Before anything is typed",
  render: () => (
    <Stage>
      <Cell caption="Neutral list, the first row highlighted">
        <Window>
          <List groups={beforeTyping} highlightedId="pasta-timer" />
        </Window>
      </Cell>
      <Cell caption="The highlight on a row of the actions">
        <Window>
          <List groups={beforeTyping} highlightedId="clipboard" />
        </Window>
      </Cell>
    </Stage>
  ),
};

export const TypedResultsWithTheMatchMarked: Story = {
  name: "Typed results, with the match marked",
  render: () => (
    <Stage>
      <Cell caption='Typed "tim", two groups'>
        <Window>
          <List groups={typed} highlightedId="set-timer" query="tim" />
        </Window>
      </Cell>
      <Cell caption="The highlight on a view">
        <Window>
          <List groups={typed} highlightedId="timers" query="tim" />
        </Window>
      </Cell>
    </Stage>
  ),
};

export const TheHighlightMoving: Story = {
  name: "The highlight moving",
  render: () => (
    <Stage>
      <Cell caption="First row">
        <Window>
          <List groups={moving} highlightedId="set-timer" query="tim" />
        </Window>
      </Cell>
      <Cell caption="Third row">
        <Window>
          <List groups={moving} highlightedId="ring" query="tim" />
        </Window>
      </Cell>
    </Stage>
  ),
};

export const Groups: Story = {
  render: () => (
    <Stage>
      <Cell caption="Four groups">
        <Window>
          <List groups={fourGroups} highlightedId="set-timer" query="t" />
        </Window>
      </Cell>
    </Stage>
  ),
};

export const TheDenseList: Story = {
  name: "The dense list",
  render: () => (
    <Stage>
      <Cell caption="The usual list">
        <Window>
          <List
            groups={needsAttention}
            highlightedId="milk"
            enterHint={false}
          />
        </Window>
      </Cell>
      <Cell caption="The dense list">
        <Window>
          <List
            groups={needsAttention}
            highlightedId="milk"
            enterHint={false}
            dense
          />
        </Window>
      </Cell>
    </Stage>
  ),
};

export const LongTitles: Story = {
  name: "Long titles",
  render: () => (
    <Stage>
      <Cell caption="Cut at the end">
        <Window>
          <List groups={longTitles} highlightedId="move" />
        </Window>
      </Cell>
    </Stage>
  ),
};

// The page scrolls the list 64 pixels down.
function ScrolledList() {
  const frame = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const list = frame.current?.querySelector("[data-launcher-results]");
    if (list) list.scrollTop = 64;
  }, []);
  return (
    <div ref={frame} className="flex min-h-[0] flex-1 flex-col">
      <List groups={scrolling} highlightedId="settings" />
    </div>
  );
}

export const Scrolling: Story = {
  render: () => (
    <Stage>
      <Cell caption="Scrolled down; the highlighted row is in sight">
        <Window height={340}>
          <Head />
          <ScrolledList />
          <Foot hints={openMore} />
        </Window>
      </Cell>
    </Stage>
  ),
};

const askHints = [
  { keys: "↵", word: "Ask Juno" },
  { keys: "Esc", word: "Clear" },
];
const clearHint = [{ keys: "Esc", word: "Clear" }];

export const NoResults: Story = {
  name: "No results",
  render: () => (
    <Stage>
      <Cell caption="Sentence and one row">
        <Window>
          <Head typed="zxq" />
          <List
            groups={askJuno}
            highlightedId="ask"
            note="Nothing matches “zxq”."
          />
          <Foot hints={askHints} />
        </Window>
      </Cell>
      <Cell caption="Out of reach">
        <Window>
          <Head typed="zxq" />
          <Banners />
          <List groups={askJunoOff} note="Nothing matches “zxq”." />
          <Foot waiting hints={clearHint} />
        </Window>
      </Cell>
      <Cell caption="In an area: no fallback">
        <Window>
          <Head typed="zxq" open="Clipboard" />
          <List groups={[]} note="Nothing on the clipboard matches “zxq”." />
          <Foot hints={clearHint} />
        </Window>
      </Cell>
    </Stage>
  ),
};

const closeHint = [{ keys: "Esc", word: "Close" }];

export const AnAreaWithNothingInIt: Story = {
  name: "An area with nothing in it",
  render: () => (
    <Stage>
      <Cell caption="The clipboard">
        <Window height={230}>
          <Head open="Clipboard" placeholder="Search the clipboard" />
          <List groups={[]} empty="Nothing on the clipboard yet" />
          <Foot hints={closeHint} />
        </Window>
      </Cell>
      <Cell caption="Notifications">
        <Window height={230}>
          <Head open="Notifications" placeholder="Search notifications" />
          <List groups={[]} empty="Nothing needs you right now" />
          <Foot hints={closeHint} />
        </Window>
      </Cell>
    </Stage>
  ),
};

// Stand-in for the core sheet: the list dimmed behind it, a card over it.
function SheetOverWindow() {
  return (
    <div className="absolute inset-[0px] flex items-center justify-center bg-[color-mix(in_srgb,var(--text)_20%,transparent)] p-4">
      <Glass
        thick
        className="relative flex w-[calc(var(--s-16)*5)] max-w-full flex-col items-center gap-3 p-4"
      >
        <span className="absolute top-2 right-2 flex size-control-sm items-center justify-center rounded-full text-text-2">
          <Icon icon={X} small />
        </span>
        <span className="flex items-center gap-2 type-body-strong">
          <Icon icon={Timer} />
          Pasta
        </span>
        <span className="type-display tabular-nums">07:12</span>
        <div className="flex flex-wrap gap-2">
          <Button>Pause</Button>
          <Button>+1 minute</Button>
          <Button kind="quiet">Cancel</Button>
        </div>
      </Glass>
    </div>
  );
}

export const AResultThatIsACard: Story = {
  name: "A result that is a card",
  render: () => (
    <Stage>
      <Cell caption="The row">
        <Window height={260}>
          <Head typed="pasta" />
          <List
            groups={pastaRow("07:12")}
            highlightedId="pasta-timer"
            query="pasta"
          />
          <Foot
            hints={[
              { keys: "↵", word: "Open" },
              { keys: "Esc", word: "Clear" },
            ]}
          />
        </Window>
      </Cell>
      <Cell caption="Enter: its sheet">
        <Window height={260}>
          <Head typed="pasta" />
          <List
            groups={pastaRow("07:12")}
            highlightedId="pasta-timer"
            query="pasta"
          />
          <Foot hints={[{ keys: "Esc", word: "Back" }]} />
          <SheetOverWindow />
        </Window>
      </Cell>
    </Stage>
  ),
};

const twoRows: LauncherResultGroup[] = [
  {
    rows: [
      { id: "clipboard", icon: ClipboardIcon, title: "Clipboard history" },
      {
        id: "set-timer",
        icon: Timer,
        title: "Set a timer",
        keys: ["Ctrl", "Shift", "T"],
      },
    ],
  },
];

export const TheKeyOfTheHighlightedRow: Story = {
  name: "The key of the highlighted row",
  render: () => (
    <Stage>
      <Cell caption="Enter only">
        <Window>
          <List groups={twoRows} highlightedId="clipboard" />
        </Window>
      </Cell>
    </Stage>
  ),
};

const stateRows: LauncherResultGroup[] = [
  {
    rows: [
      { id: "rest", icon: Timer, title: "Rest" },
      { id: "hover", icon: Timer, title: "Pointed at", state: "hover" },
      { id: "pressed", icon: Timer, title: "Pressed", state: "active" },
      { id: "focus", icon: Timer, title: "Focus", state: "focus" },
      { id: "highlighted", icon: Timer, title: "Highlighted" },
      {
        id: "off",
        icon: Sparkle,
        title: "Needs home",
        description: "Home cannot be reached",
        disabled: true,
      },
    ],
  },
];

// Pointed at, pressed and focus are stills of the pointer and key states.
export const RowStates: Story = {
  name: "Row states",
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="active"]'],
      // The ring belongs to the row's own button.
      focusVisible: ['[data-state="focus"] > button'],
    },
  },
  render: () => (
    <Stage>
      <Cell caption="The states">
        <Window>
          <List groups={stateRows} highlightedId="highlighted" />
        </Window>
      </Cell>
    </Stage>
  ),
};

// Home out of reach: only the timer is running, and Talk to Juno is off.
const afterHome: LauncherResultGroup[] = [
  { ...runningNow, rows: runningNow.rows.slice(0, 1) },
  {
    ...allActions,
    rows: allActions.rows.map((row) =>
      row.id === "talk"
        ? { ...row, description: "Needs home", disabled: true }
        : row,
    ),
  },
];

const lightPreview = "Meeting moved to 15:00, room 3. Bring the printed plan.";

export const TheThreePartsTogetherInTheWindow: Story = {
  name: "The three parts together in the window",
  render: () => (
    <Stage>
      <Cell caption="Before typing, 440 wide">
        <Window>
          <Head />
          <List groups={beforeTyping} highlightedId="pasta-timer" />
          <Foot hints={openMore} />
        </Window>
      </Cell>
      <Cell caption="Typed results, 440 wide">
        <Window>
          <Head typed="tim" />
          <List groups={typed} highlightedId="set-timer" query="tim" />
          <Foot
            hints={[
              { keys: "↵", word: "Run" },
              { keys: ["Ctrl", "K"], word: "More" },
              { keys: "Esc", word: "Clear" },
            ]}
          />
        </Window>
      </Cell>
      <Cell caption="The clipboard area, 540 wide, with a stand-in preview">
        <Window width={540} height={330}>
          <Head open="Clipboard" placeholder="Search the clipboard" />
          <div className="flex min-h-[0] flex-1">
            <div className="flex min-h-[0] w-[250px] flex-none flex-col border-line border-r border-solid">
              <List groups={clipboardGroups} highlightedId="meeting" />
            </div>
            <div className="flex min-w-[0] flex-1 flex-col gap-2 p-3">
              <div className="type-body rounded-md bg-surface-2 p-3">
                {lightPreview}
              </div>
              <span className="type-label text-text-2">
                Text, from Firefox, 4 minutes ago
              </span>
            </div>
          </div>
          <Foot
            hints={[
              { keys: "↵", word: "Copy" },
              { keys: ["Ctrl", "K"], word: "More" },
              { keys: "Esc", word: "Close" },
            ]}
          />
        </Window>
      </Cell>
      <Cell caption="Home out of reach, 440 wide">
        <Window>
          <Head />
          <Banners />
          <List groups={afterHome} highlightedId="pasta-timer" />
          <Foot waiting hints={openMore.slice(0, 2)} />
        </Window>
      </Cell>
    </Stage>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <Stage>
      <Cell caption="No blur">
        <Window fallback="no-blur">
          <Head typed="tim" />
          <List groups={typed} highlightedId="set-timer" query="tim" />
        </Window>
      </Cell>
    </Stage>
  ),
};

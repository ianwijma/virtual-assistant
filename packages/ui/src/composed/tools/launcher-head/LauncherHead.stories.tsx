import {
  ArrowUp,
  Bell,
  ChatCircle,
  Clipboard,
  ClipboardText,
  ClockCounterClockwise,
  Gear,
  Image,
  Link,
  ListChecks,
  PushPin,
  Timer,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Hint, Hints, Key, Keys } from "../../../core/key/Key";
import { Label } from "../../../core/label/Label";
import { List, Row, RowNumber, RowTime } from "../../../core/row/Row";
import {
  Cell,
  Cells,
  FocusOnMount,
  Wallpaper,
} from "../../../core/story/stories";
import { Glass } from "../../../core/surface/Surface";
import {
  type LauncherArea,
  LauncherHead,
  type LauncherHeadProps,
} from "./LauncherHead";

const meta: Meta<typeof LauncherHead> = {
  title: "Tools/Launcher Head",
  component: LauncherHead,
};
export default meta;
type Story = StoryObj<typeof LauncherHead>;

const areas: LauncherArea[] = [
  {
    id: "clipboard",
    name: "Clipboard",
    icon: <Clipboard />,
    placeholder: "Search the clipboard",
  },
  {
    id: "timers",
    name: "Timers",
    icon: <Timer />,
    placeholder: "Search timers",
  },
  {
    id: "lists",
    name: "Lists",
    icon: <ListChecks />,
    placeholder: "Search lists",
  },
  {
    id: "notifications",
    name: "Notifications",
    icon: <Bell />,
    placeholder: "Search notifications",
  },
];

const defaultPlaceholder = "Search commands, views and clipboard";

// The chip states are stills, drawn with the pseudo-states addon.
const chipStates = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

// The window, which is a screen of its own: thick glass, compact.
function Window({
  width = 440,
  height,
  chipsOnly,
  children,
}: {
  width?: number;
  height?: number;
  chipsOnly?: boolean;
  children: ReactNode;
}) {
  return (
    <Glass
      thick
      className={
        chipsOnly
          ? "relative flex max-w-full flex-none flex-col overflow-hidden rounded-xl [&_[data-launcher-head]>div:first-child]:hidden"
          : "relative flex max-w-full flex-none flex-col overflow-hidden rounded-xl"
      }
      style={{ width, height }}
    >
      {children}
    </Glass>
  );
}

function Head({
  caption,
  width,
  chipsOnly,
  ...props
}: Partial<LauncherHeadProps> & {
  caption: string;
  width?: number;
  /** The page's chip stills show the row without the line. */
  chipsOnly?: boolean;
}) {
  return (
    <Cell caption={caption}>
      <Window width={width} chipsOnly={chipsOnly}>
        <LauncherHead
          areas={areas}
          placeholder={defaultPlaceholder}
          {...props}
        />
      </Window>
    </Cell>
  );
}

// The page's bare ground: the desktop behind the window, compact.
function OnDesktop({ children }: { children: ReactNode }) {
  return (
    <Wallpaper className="compact rounded-xl p-6">
      <Cells align="top">{children}</Cells>
    </Wallpaper>
  );
}

export const EmptyAndTyping: Story = {
  name: "Empty, and typing",
  render: () => (
    <OnDesktop>
      <Head caption="Empty: the caret and the placeholder" />
      <Head caption="Typing" defaultValue="tim" />
      <Head
        caption="Long words: cut at the end"
        defaultValue="Move the dentist appointment from Thursday to the following Monday afternoon"
      />
    </OnDesktop>
  ),
};

export const TheChips: Story = {
  name: "The chips",
  parameters: chipStates,
  render: () => (
    <OnDesktop>
      <Head chipsOnly caption="Rest" />
      <Head chipsOnly caption="Pointed at" chipStates={{ timers: "hover" }} />
      <Head chipsOnly caption="Pressed" chipStates={{ timers: "active" }} />
      <Head
        chipsOnly
        caption="Focused by Tab"
        chipStates={{ timers: "focus" }}
      />
      <Head chipsOnly caption="On: its area is open" area="timers" />
      <Head
        chipsOnly
        caption="On and focused"
        area="timers"
        chipStates={{ timers: "focus" }}
      />
    </OnDesktop>
  ),
};

export const AChipFocusedByTheKeyboard: Story = {
  name: "A chip focused by the keyboard",
  parameters: chipStates,
  render: () => (
    <OnDesktop>
      <Cell caption="The line has the keyboard">
        <Window>
          <FocusOnMount>
            <LauncherHead areas={areas} placeholder={defaultPlaceholder} />
          </FocusOnMount>
        </Window>
      </Cell>
      <Head
        caption="Tab: the first chip"
        away
        chipStates={{ clipboard: "focus" }}
      />
      <Head
        caption="Tab, Tab, Tab: Notifications"
        away
        chipStates={{ notifications: "focus" }}
      />
      <Head caption="The last chip: All" away chipStates={{ all: "focus" }} />
    </OnDesktop>
  ),
};

export const AnAreaIsOpen: Story = {
  name: "An area is open",
  render: () => (
    <OnDesktop>
      <Head caption="The clipboard is open" area="clipboard" />
      <Head caption="Notifications" area="notifications" />
      <Head caption="Timers" area="timers" />
      <Head caption="Lists" area="lists" />
      <Head
        caption="Typing in the clipboard"
        area="clipboard"
        defaultValue="invoice"
      />
    </OnDesktop>
  ),
};

// The compact chat bar belongs to the conversation: a plain stand-in here.
function ChatBarStandIn({ words }: { words?: string }) {
  return (
    <div className="flex h-[44px] w-full items-center gap-2 rounded-full bg-surface py-1 pr-1 pl-5 outline-solid outline-accent outline-focus -outline-offset-2">
      <span className="type-body flex flex-1 items-center text-text">
        {words ?? <span className="text-text-3">Type to Juno…</span>}
      </span>
      <span
        className={
          words
            ? "grid size-8 place-items-center rounded-full bg-accent text-on-accent"
            : "grid size-8 place-items-center rounded-full bg-control-hover text-text-3"
        }
      >
        <ArrowUp className="size-icon-sm" />
      </span>
    </div>
  );
}

export const Talking: Story = {
  name: "Talking",
  render: () => (
    <OnDesktop>
      <Head
        caption="Typing to Juno"
        chatBar={<ChatBarStandIn words="What is on my list?" />}
      />
      <Head caption="Empty" chatBar={<ChatBarStandIn />} />
    </OnDesktop>
  ),
};

export const WaitingForTheServer: Story = {
  name: "Waiting for the server",
  render: () => (
    <OnDesktop>
      <Head caption="Waiting" defaultValue="timer" waiting waitStill />
      <Head
        caption="Waiting, in an area"
        area="notifications"
        waiting
        waitStill
      />
    </OnDesktop>
  ),
};

export const HomeCannotBeReached: Story = {
  name: "Home cannot be reached",
  render: () => (
    <OnDesktop>
      <Head caption="Out of reach" unreachable={{ copyFrom: "14:02" }} />
      <Head
        caption="Out of reach, typing"
        defaultValue="tim"
        unreachable={{ copyFrom: "14:02" }}
      />
    </OnDesktop>
  ),
};

// Stand-ins for the results and the foot, which are other parts. Rows show
// icons, not drawn characters (decision, components.md).
function ResultsStandIn({ children }: { children: ReactNode }) {
  return <List kind="inset">{children}</List>;
}

function FootStandIn({ hints }: { hints: [string | string[], string][] }) {
  return (
    <div className="flex flex-none items-center gap-3 border-t border-line border-solid px-3 py-2">
      <span className="type-label flex items-center gap-2 text-text">
        <Avatar size={24} className="accent-tide">
          A
        </Avatar>
        Alex
      </span>
      <Hints className="ml-auto gap-3 p-[0]">
        {hints.map(([keys, word]) => (
          <Hint key={word} keys={keys}>
            {word}
          </Hint>
        ))}
      </Hints>
    </div>
  );
}

const enter = <Key>↵</Key>;

function TypedWindow({ width }: { width?: number }) {
  return (
    <Window width={width}>
      <LauncherHead
        areas={areas}
        placeholder={defaultPlaceholder}
        defaultValue="tim"
      />
      <ResultsStandIn>
        <Label>Actions</Label>
        <Row
          inline
          selected
          leading={<Timer />}
          title="Set a timer"
          description="Start a countdown"
          end={enter}
        />
        <Row inline leading={<ChatCircle />} title="Talk to Juno with “tim”" />
        <Label>Views</Label>
        <Row
          inline
          leading={<Timer />}
          title="Timers"
          description="1 running"
        />
        <Row inline leading={<ClockCounterClockwise />} title="Timeline" />
      </ResultsStandIn>
      <FootStandIn
        hints={[
          ["↵", "Run"],
          [["Ctrl", "K"], "More"],
          ["Esc", "Clear"],
        ]}
      />
    </Window>
  );
}

function Together() {
  return (
    <div>
      <div className="flex w-fit flex-col gap-4">
        <TogetherCompact />
        <Wallpaper className="rounded-xl p-6">
          <Cells align="top">
            <Cell caption="Roomy, for reference, 540 wide">
              <TypedWindow width={540} />
            </Cell>
          </Cells>
        </Wallpaper>
      </div>
    </div>
  );
}

function TogetherCompact() {
  return (
    <OnDesktop>
      <Cell caption="Before typing, 440 wide">
        <Window>
          <LauncherHead areas={areas} placeholder={defaultPlaceholder} />
          <ResultsStandIn>
            <Label>Running now</Label>
            <Row
              inline
              selected
              leading={<Timer />}
              title="Pasta timer"
              description="Ends at 18:40"
              end={
                <>
                  <RowNumber>07:12</RowNumber>
                  {enter}
                </>
              }
            />
            <Row
              inline
              leading={<ChatCircle />}
              title="Call with Juno"
              description="In progress"
              end={<RowNumber>02:41</RowNumber>}
            />
            <Label>All actions, most used first</Label>
            <Row
              inline
              leading={<Clipboard />}
              title="Clipboard history"
              end={<Keys keys={["Ctrl", "Shift", "V"]} />}
            />
            <Row inline leading={<ChatCircle />} title="Talk to Juno" />
            <Row
              inline
              leading={<Timer />}
              title="Set a timer"
              description="Start a countdown"
              end={<Keys keys={["Ctrl", "Shift", "T"]} />}
            />
            <Row
              inline
              leading={<ListChecks />}
              title="Open a list"
              description="Shopping, packing"
            />
            <Row
              inline
              leading={<Gear />}
              title="Settings"
              end={<Keys keys={["Ctrl", ","]} />}
            />
            <Row inline leading={<Bell />} title="Notifications" />
          </ResultsStandIn>
          <FootStandIn
            hints={[
              ["↵", "Open"],
              [["Ctrl", "K"], "More"],
              ["Esc", "Close"],
            ]}
          />
        </Window>
      </Cell>
      <Cell caption="Typed results, 440 wide">
        <TypedWindow />
      </Cell>
      <Cell caption="The clipboard area, 540 wide, with a stand-in preview">
        <Window width={540} height={330}>
          <LauncherHead
            areas={areas}
            placeholder={defaultPlaceholder}
            area="clipboard"
          />
          <div className="flex min-h-[0] flex-1 overflow-hidden">
            <div className="flex w-[250px] min-h-[0] flex-none flex-col overflow-hidden border-r border-line border-solid">
              <ResultsStandIn>
                <Label>Pinned</Label>
                <Row
                  inline
                  leading={<ClipboardText />}
                  title="12 Rowan Street, flat 4"
                  end={<PushPin />}
                />
                <Label>Today</Label>
                <Row
                  inline
                  selected
                  leading={<ClipboardText />}
                  title="Meeting moved to 15:00, room 3"
                  end={enter}
                />
                <Row
                  inline
                  leading={<Link />}
                  title="https://example.com/recipes/pasta-al-limone"
                  end={<RowTime>4 m</RowTime>}
                />
                <Row
                  inline
                  leading={<Image />}
                  title="Screenshot 14:02"
                  end={<RowTime>9 m</RowTime>}
                />
                <Row
                  inline
                  leading={<ClipboardText />}
                  title="Order 48213 has shipped"
                  end={<RowTime>1 h</RowTime>}
                />
              </ResultsStandIn>
            </div>
            <div className="flex min-w-[0] flex-1 flex-col gap-2 p-3">
              <div className="type-body rounded-md bg-surface-2 p-3">
                Meeting moved to 15:00, room 3. Bring the printed plan.
              </div>
              <span className="type-label text-text-2">
                Text, from Firefox, 4 minutes ago
              </span>
            </div>
          </div>
          <FootStandIn
            hints={[
              ["↵", "Copy"],
              [["Ctrl", "K"], "More"],
              ["Esc", "Close"],
            ]}
          />
        </Window>
      </Cell>
      <Cell caption="Home cannot be reached, 440 wide">
        <Window>
          <LauncherHead
            areas={areas}
            placeholder={defaultPlaceholder}
            unreachable={{ copyFrom: "14:02" }}
          />
          <ResultsStandIn>
            <Label>Running now</Label>
            <Row
              inline
              selected
              leading={<Timer />}
              title="Pasta timer"
              description="Ends at 18:40"
              end={
                <>
                  <RowNumber>07:12</RowNumber>
                  {enter}
                </>
              }
            />
            <Label>All actions, most used first</Label>
            <Row
              inline
              leading={<Clipboard />}
              title="Clipboard history"
              end={<Keys keys={["Ctrl", "Shift", "V"]} />}
            />
          </ResultsStandIn>
          <FootStandIn
            hints={[
              ["↵", "Open"],
              [["Ctrl", "K"], "More"],
              ["Esc", "Close"],
            ]}
          />
        </Window>
      </Cell>
    </OnDesktop>
  );
}

export const TheThreePartsTogetherInTheWindow: Story = {
  name: "The three parts together in the window",
  render: () => <Together />,
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <OnDesktop>
      <Cell caption="No blur">
        <Glass
          thick
          fallback="no-blur"
          className="relative flex w-[440px] max-w-full flex-col overflow-hidden rounded-xl"
        >
          <LauncherHead
            areas={areas}
            placeholder={defaultPlaceholder}
            defaultValue="tim"
          />
        </Glass>
      </Cell>
    </OnDesktop>
  ),
};

// The keys are tried in a story, with real focus.
export const TheKeysInUse: Story = {
  name: "The keys in use",
  render: () => {
    function Live() {
      const [closed, setClosed] = useState(false);
      return (
        <OnDesktop>
          <Cell
            caption={
              closed ? "Esc closed it" : "Tab, Left, Right and Esc work here"
            }
          >
            <Window>
              <FocusOnMount>
                <LauncherHead
                  areas={areas}
                  placeholder={defaultPlaceholder}
                  onClose={() => setClosed(true)}
                />
              </FocusOnMount>
            </Window>
          </Cell>
        </OnDesktop>
      );
    }
    return <Live />;
  },
};

import {
  ArrowBendUpLeft,
  ArrowRight,
  ArrowSquareOut,
  ArrowUp,
  BellSimpleZ,
  Check,
  Clipboard as ClipboardIcon,
  Copy,
  Devices,
  FloppyDisk,
  Gear,
  Image as ImageIcon,
  Link as LinkIcon,
  ListPlus,
  MagnifyingGlass,
  Moon,
  NotePencil,
  PencilSimple,
  Plus,
  Power,
  PushPin,
  Sparkle,
  TextAa,
  Timer,
  Trash,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { Hint, Hints } from "../../../core/key/Key";
import { List, Row, RowTime } from "../../../core/row/Row";
import { Search } from "../../../core/search/Search";
import { Cell, OnBackdrop } from "../../../core/story/stories";
import { Glass, Scrim, Surface } from "../../../core/surface/Surface";
import {
  ActionPanel,
  type ActionPanelGroup,
  type PanelAction,
} from "./ActionPanel";

const meta: Meta<typeof ActionPanel> = {
  title: "Tools/Action Panel",
  component: ActionPanel,
};
export default meta;
type Story = StoryObj<typeof ActionPanel>;

// ---- The actions of the page. Words and keys as on the page.

const copy: PanelAction = {
  id: "copy",
  label: "Copy",
  icon: Copy,
  keyHint: "↵",
};
const pin: PanelAction = {
  id: "pin",
  label: "Pin",
  icon: PushPin,
  keyHint: "Ctrl P",
};
const save: PanelAction = {
  id: "save",
  label: "Save to a file…",
  icon: FloppyDisk,
  keyHint: "Ctrl S",
};
const send: PanelAction = {
  id: "send",
  label: "Send to a device",
  icon: ArrowUp,
  keyHint: "Ctrl T",
};
const plainText: PanelAction = {
  id: "plain-text",
  label: "Copy as plain text",
  icon: TextAa,
  keyHint: "Ctrl ⇧ C",
};
const edit: PanelAction = {
  id: "edit",
  label: "Edit",
  icon: PencilSimple,
  keyHint: "Ctrl E",
};
const open: PanelAction = {
  id: "open",
  label: "Open",
  icon: ArrowSquareOut,
  keyHint: "Ctrl O",
};
const remove: PanelAction = {
  id: "delete",
  label: "Delete",
  icon: Trash,
  keyHint: "Ctrl ⌫",
  danger: true,
};

const everyItem = [copy, pin, save, send];

const copiedText: ActionPanelGroup[] = [
  { actions: everyItem },
  { actions: [plainText, edit] },
  { actions: [remove] },
];
const copiedLink: ActionPanelGroup[] = [
  { actions: everyItem },
  { actions: [open] },
  { actions: [remove] },
];
const notification: ActionPanelGroup[] = [
  {
    actions: [
      { id: "ack", label: "Acknowledge", icon: Check, keyHint: "Ctrl D" },
      {
        id: "snooze-morning",
        label: "Snooze until tomorrow morning",
        icon: Moon,
        keyHint: "Ctrl L",
      },
      {
        id: "snooze",
        label: "Snooze…",
        icon: BellSimpleZ,
        keyHint: "Ctrl ⇧ L",
      },
    ],
  },
  {
    actions: [
      { id: "reply", label: "Reply", icon: ArrowBendUpLeft, keyHint: "Ctrl R" },
      {
        id: "open-email",
        label: "Open the email",
        icon: ArrowSquareOut,
        keyHint: "Ctrl O",
      },
    ],
  },
  { actions: [remove] },
];
const timer: ActionPanelGroup[] = [
  {
    actions: [
      { id: "rename", label: "Rename", icon: PencilSimple, keyHint: "Ctrl E" },
      {
        id: "move",
        label: "Move to Living room tablet",
        icon: Devices,
        keyHint: "Ctrl T",
      },
    ],
  },
  {
    actions: [
      { id: "pause", label: "Pause", icon: Timer, keyHint: "Ctrl Space" },
      {
        id: "add-minute",
        label: "Add 1 minute",
        icon: Plus,
        keyHint: "Ctrl +",
      },
    ],
  },
  {
    actions: [{ ...remove, id: "cancel", label: "Cancel the timer" }],
  },
];
const launcherAction: ActionPanelGroup[] = [
  {
    actions: [{ id: "run", label: "Run", icon: ArrowRight, keyHint: "↵" }, pin],
  },
  { actions: [{ ...edit, label: "Edit its shortcut" }] },
  {
    actions: [{ ...remove, id: "remove", label: "Remove from the launcher" }],
  },
];
const manyActions: ActionPanelGroup[] = [
  { actions: everyItem },
  {
    actions: [
      plainText,
      edit,
      {
        id: "list",
        label: "Add to a list…",
        icon: ListPlus,
        keyHint: "Ctrl ⇧ A",
      },
      {
        id: "note",
        label: "Make a note from it",
        icon: NotePencil,
        keyHint: "Ctrl ⇧ N",
      },
      {
        id: "ask",
        label: "Ask Juno about it",
        icon: Sparkle,
        keyHint: "Ctrl ⇧ J",
      },
    ],
  },
  { actions: [remove] },
];
const offline: ActionPanelGroup[] = [
  {
    actions: [
      copy,
      pin,
      save,
      { ...send, disabled: true, reason: "Home cannot be reached" },
    ],
  },
  { actions: [open] },
  { actions: [remove] },
];
const longNames: ActionPanelGroup[] = [
  {
    actions: [
      {
        id: "snooze-eight",
        label: "Snooze until tomorrow morning, at eight o’clock",
        icon: Moon,
        keyHint: "Ctrl L",
      },
      {
        id: "snooze-choose",
        label: "Snooze until a day and a time that you choose",
        icon: BellSimpleZ,
        keyHint: "Ctrl ⇧ L",
      },
      {
        id: "move-tablet",
        label: "Move to the tablet in the living room",
        icon: Devices,
        keyHint: "Ctrl T",
      },
    ],
  },
  {
    actions: [
      {
        ...remove,
        label: "Delete this notification and the email it came from",
      },
    ],
  },
];
const trayMenu = (reachable: boolean): ActionPanelGroup[] => [
  {
    actions: [
      { id: "launcher", label: "Open the launcher", icon: MagnifyingGlass },
      { id: "settings", label: "Settings", icon: Gear, keyHint: "Ctrl ," },
    ],
  },
  {
    actions: [
      {
        id: "connection",
        label: reachable ? "Connected to home" : "Cannot reach home",
        statusContent: reachable ? (
          <Chip kind="success" dot>
            Connected to home
          </Chip>
        ) : (
          <Chip kind="warning" dot>
            Cannot reach home
          </Chip>
        ),
      },
    ],
  },
  {
    actions: [
      {
        id: "quit",
        label: "Quit Juno",
        icon: Power,
        danger: true,
      },
    ],
  },
];

// The page's bare ground: the soft backdrop, cells at their tops.
function Stage({ children }: { children: ReactNode }) {
  return <OnBackdrop align="top">{children}</OnBackdrop>;
}

export const KindsOfItem: Story = {
  name: "Kinds of item",
  render: () => (
    <Stage>
      <Cell caption="A copied text">
        <ActionPanel groups={copiedText} defaultHighlightedId="copy" />
      </Cell>
      <Cell caption="A copied link: Open is its own">
        <ActionPanel groups={copiedLink} defaultHighlightedId="open" />
      </Cell>
      <Cell caption="A copied image">
        <ActionPanel groups={copiedLink} defaultHighlightedId={null} />
      </Cell>
      <Cell caption="A notification (an email)">
        <ActionPanel groups={notification} defaultHighlightedId="reply" />
      </Cell>
      <Cell caption="A timer, with its keys">
        <ActionPanel groups={timer} defaultHighlightedId="pause" />
      </Cell>
      <Cell caption="An action of the launcher">
        <ActionPanel groups={launcherAction} defaultHighlightedId="run" />
      </Cell>
    </Stage>
  ),
};

export const TheHighlightedAction: Story = {
  name: "The highlighted action",
  parameters: {
    pseudo: { hover: ['[data-state="hover"]'] },
  },
  render: () => (
    <Stage>
      <Cell caption="On the first">
        <ActionPanel groups={copiedText} defaultHighlightedId="copy" />
      </Cell>
      <Cell caption="Moved into the second group">
        <ActionPanel groups={copiedText} defaultHighlightedId="plain-text" />
      </Cell>
      <Cell caption="On the dangerous one">
        <ActionPanel groups={copiedText} defaultHighlightedId="delete" />
      </Cell>
      <Cell caption="Pointed at">
        <ActionPanel
          groups={copiedText.map((group) => ({
            actions: group.actions.map((action) =>
              action.id === "save"
                ? { ...action, state: "hover" as const }
                : action,
            ),
          }))}
          defaultHighlightedId={null}
        />
      </Cell>
    </Stage>
  ),
};

export const WithAKeyboardAndByTouch: Story = {
  name: "With a keyboard and by touch",
  render: () => (
    <Stage>
      <Cell caption="Keyboard: opened with Ctrl K">
        <ActionPanel groups={copiedLink} defaultHighlightedId="open" />
      </Cell>
      <Cell caption="Touch or right click: no keys">
        <ActionPanel
          groups={copiedLink}
          form="touch"
          defaultHighlightedId="open"
        />
      </Cell>
      <Cell caption="Touch: a notification">
        <ActionPanel
          groups={notification}
          form="touch"
          defaultHighlightedId="reply"
        />
      </Cell>
    </Stage>
  ),
};

export const ASearchLineWhenThereAreMany: Story = {
  name: "A search line when there are many",
  render: () => (
    <Stage>
      <Cell caption="Ten actions: the line and a list that scrolls past eight">
        <ActionPanel groups={manyActions} defaultHighlightedId="copy" />
      </Cell>
      <Cell caption="Typed “to”: three actions match">
        <ActionPanel groups={manyActions} defaultQuery="to" />
      </Cell>
      <Cell caption="Nothing matches">
        <ActionPanel groups={manyActions} defaultQuery="zz" />
      </Cell>
    </Stage>
  ),
};

export const AnActionThatCannotWorkNow: Story = {
  name: "An action that cannot work now",
  render: () => (
    <Stage>
      <Cell caption="Keyboard: Send to a device is off">
        <ActionPanel groups={offline} defaultHighlightedId={null} />
      </Cell>
      <Cell caption="Touch: the same reason, no keys">
        <ActionPanel
          groups={offline}
          form="touch"
          defaultHighlightedId={null}
        />
      </Cell>
    </Stage>
  ),
};

export const LongNames: Story = {
  name: "Long names",
  render: () => (
    <Stage>
      <Cell caption="Keyboard: cut with dots">
        <ActionPanel groups={longNames} defaultHighlightedId="snooze-eight" />
      </Cell>
      <Cell caption="Touch: wraps">
        <ActionPanel
          groups={longNames}
          form="touch"
          defaultHighlightedId="snooze-eight"
        />
      </Cell>
    </Stage>
  ),
};

// A stand-in launcher window: this page only (the real window is a screen of its own).
function LauncherWindow() {
  const rows = [
    { icon: ClipboardIcon, title: "Pasta, 8 minutes", time: "now" },
    { icon: LinkIcon, title: "recipes.example/pasta", time: "4 m" },
    { icon: ImageIcon, title: "Image, 1200 × 800", time: "1 h" },
    { icon: ClipboardIcon, title: "Pick up the parcel", time: "2 h" },
  ];
  return (
    <Glass
      thick
      className="relative flex h-[440px] w-[720px] max-w-full flex-none flex-col gap-2 overflow-hidden p-2"
    >
      <Search launcher readOnly placeholder="Search what you copied" />
      <List
        kind="inset"
        className="w-[300px] flex-1 self-start overflow-hidden"
      >
        {rows.map((row, place) => (
          <Row
            key={row.title}
            selected={place === 0}
            leading={<Icon icon={row.icon} small />}
            title={row.title}
            end={<RowTime>{row.time}</RowTime>}
          />
        ))}
      </List>
      <Hints className="px-[0px] py-[0px]">
        <Hint keys="↵" end>
          Copy
        </Hint>
        <Hint keys={["Ctrl", "K"]}>Actions</Hint>
      </Hints>
      <div className="absolute right-3 bottom-3 z-[4]">
        <ActionPanel groups={copiedLink} defaultHighlightedId="open" />
      </div>
    </Glass>
  );
}

export const InTheLauncher: Story = {
  name: "In the launcher",
  render: () => (
    <div className="compact">
      <Stage>
        <Cell caption="Compact, over a stand-in launcher window (this page only)">
          <LauncherWindow />
        </Cell>
      </Stage>
    </div>
  ),
};

// A stand-in for the phone's clipboard list, the bars left out (this page only).
function PhoneSlice() {
  const rows = [
    {
      icon: ClipboardIcon,
      title: "Pick up the parcel from next door",
      sub: "Sam’s phone · 14 min ago",
    },
    {
      icon: LinkIcon,
      title: "recipes.example/pasta",
      sub: "Alex’s desktop · 2 min ago",
    },
    {
      icon: ImageIcon,
      title: "Image, 1200 × 800",
      sub: "Kitchen tablet · 1 h ago",
    },
    {
      icon: ClipboardIcon,
      title: "Dinner on Saturday",
      sub: "This phone · 3 h ago",
    },
  ];
  return (
    <div className="relative h-[600px] w-[340px] max-w-full flex-none overflow-hidden rounded-lg border border-line border-solid bg-bg">
      <div className="p-3">
        <Surface>
          <List>
            {rows.map((row) => (
              <Row
                key={row.title}
                leading={<Icon icon={row.icon} small />}
                title={row.title}
                description={row.sub}
              />
            ))}
          </List>
        </Surface>
      </div>
      <Scrim className="absolute inset-[0px] z-[5]" />
      <div className="absolute top-[131px] right-3 left-3 z-[6]">
        <Row
          float
          leading={<Icon icon={LinkIcon} small />}
          title="recipes.example/pasta"
          description="Alex’s desktop · 2 min ago"
        />
      </div>
      <div className="absolute top-[199px] right-3 left-3 z-[6]">
        <ActionPanel
          groups={copiedLink}
          form="touch"
          defaultHighlightedId="open"
          className="w-full"
        />
      </div>
    </div>
  );
}

export const OnAPhoneOverAList: Story = {
  name: "On a phone, over a list",
  render: () => (
    <Stage>
      <Cell caption="Held row, the touch form">
        <PhoneSlice />
      </Cell>
    </Stage>
  ),
};

export const TheTrayIconsMenu: Story = {
  name: "The tray icon's menu",
  render: () => (
    <div className="compact">
      <Stage>
        <Cell caption="Home is reachable">
          <ActionPanel
            groups={trayMenu(true)}
            form="tray"
            defaultHighlightedId="launcher"
          />
        </Cell>
        <Cell caption="Home cannot be reached">
          <ActionPanel
            groups={trayMenu(false)}
            form="tray"
            defaultHighlightedId="launcher"
          />
        </Cell>
      </Stage>
    </div>
  ),
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <div className="flex flex-col gap-4">
      <div className="roomy">
        <Stage>
          <Cell caption="Roomy">
            <ActionPanel groups={copiedText} defaultHighlightedId="copy" />
          </Cell>
        </Stage>
      </div>
      <div className="compact">
        <Stage>
          <Cell caption="Compact">
            <ActionPanel groups={copiedText} defaultHighlightedId="copy" />
          </Cell>
          <Cell caption="Compact, touch form">
            <ActionPanel
              groups={notification}
              form="touch"
              defaultHighlightedId="reply"
            />
          </Cell>
        </Stage>
      </div>
    </div>
  ),
};

export const KeysForTheTimersOwnActions: Story = {
  name: "Keys for the timer's own actions",
  render: () => (
    <Stage>
      <Cell caption="A timer, with its keys">
        <ActionPanel groups={timer} defaultHighlightedId="pause" />
      </Cell>
    </Stage>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <Stage>
      <Cell caption="No blur">
        <ActionPanel
          groups={copiedText}
          defaultHighlightedId="copy"
          fallback="no-blur"
        />
      </Cell>
    </Stage>
  ),
};

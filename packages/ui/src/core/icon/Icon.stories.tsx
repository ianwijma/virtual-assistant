import {
  Alarm,
  ArrowBendUpLeft,
  ArrowCounterClockwise,
  ArrowRight,
  ArrowSquareOut,
  ArrowUp,
  Bell,
  Brain,
  CaretDown,
  CaretLeft,
  CaretRight,
  ChatCircle,
  ChatCircleText,
  Check,
  Clipboard,
  ClipboardText,
  Clock,
  ClockCountdown,
  ClockCounterClockwise,
  CloudArrowUp,
  CloudSlash,
  ClosedCaptioning,
  Copy,
  Cursor,
  Desktop,
  DeviceMobile,
  DeviceTablet,
  Devices,
  DotsSixVertical,
  DotsThree,
  Ear,
  EnvelopeSimple,
  FloppyDisk,
  Gear,
  Globe,
  GlobeHemisphereWest,
  HandWaving,
  Hourglass,
  House,
  HouseSimple,
  Image,
  Images,
  Info,
  Laptop,
  Link,
  ListChecks,
  ListMagnifyingGlass,
  LockSimple,
  MagnifyingGlass,
  Microphone,
  MicrophoneSlash,
  Moon,
  PaintBrushBroad,
  Palette,
  PencilSimple,
  PhoneDisconnect,
  type Icon as PhosphorIcon,
  Plus,
  Power,
  PushPin,
  PuzzlePiece,
  Question,
  Receipt,
  ShieldCheck,
  Shuffle,
  Sliders,
  Sparkle,
  SpeakerHigh,
  SpeakerSlash,
  SquaresFour,
  Sun,
  TextAa,
  Timer,
  ToggleLeft,
  Trash,
  UserCircle,
  Users,
  Vibrate,
  Warning,
  WifiSlash,
  X,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Badged, Count } from "../badge/Badge";
import { Cell, Cells, OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Icon, IconBox, IconSymbol } from "./Icon";

const meta: Meta<typeof Icon> = { title: "Core/Icon", component: Icon };
export default meta;
type Story = StoryObj<typeof Icon>;

const iconRow = "flex items-center gap-[10px]";

export const SizesAndColour: Story = {
  name: "Sizes and colour",
  render: () => (
    <OnGlass>
      <div className="flex flex-col gap-4">
        <Cells>
          <Cell caption="Roomy: 22 and 18">
            <span className={iconRow}>
              <Icon icon={Bell} />
              <Icon icon={Bell} small />
            </span>
          </Cell>
          <Cell caption="Compact: 16 and 14">
            <span className={`compact ${iconRow}`}>
              <Icon icon={Bell} />
              <Icon icon={Bell} small />
            </span>
          </Cell>
          <Cell caption="Text colour">
            <span className={iconRow}>
              <Icon icon={Clock} />
              <span className="type-label">Beside a word</span>
            </span>
          </Cell>
          <Cell caption="Secondary text">
            <span className={`${iconRow} text-text-2`}>
              <Icon icon={Clock} />
              <span className="type-label">Secondary</span>
            </span>
          </Cell>
          <Cell caption="Disabled">
            <span className={`${iconRow} text-text-3`}>
              <Icon icon={Clock} />
              <span className="type-label">Disabled</span>
            </span>
          </Cell>
        </Cells>
        <Cells>
          <Cell caption="Accent">
            <Icon icon={Gear} tone="accent" />
          </Cell>
          <Cell caption="Success">
            <Icon icon={Check} tone="success" />
          </Cell>
          <Cell caption="Warning">
            <Icon icon={Warning} tone="warning" />
          </Cell>
          <Cell caption="Danger">
            <Icon icon={Trash} tone="danger" />
          </Cell>
        </Cells>
      </div>
    </OnGlass>
  ),
};

// Every name of the page's set, with its Phosphor equal. Some icons are
// held under two names, as on the page.
const set: Record<string, PhosphorIcon> = {
  alarm: Alarm,
  all: SquaresFour,
  "arrow-counter-clockwise": ArrowCounterClockwise,
  "arrow-right": ArrowRight,
  assistant: Sparkle,
  back: CaretLeft,
  bell: Bell,
  brain: Brain,
  caret: CaretRight,
  "caret-down": CaretDown,
  "caret-left": CaretLeft,
  "caret-right": CaretRight,
  caretdown: CaretDown,
  cc: ClosedCaptioning,
  chat: ChatCircle,
  "chat-circle": ChatCircle,
  "chat-circle-text": ChatCircleText,
  check: Check,
  clip: Clipboard,
  "clipboard-text": ClipboardText,
  clock: Clock,
  "clock-counter-clockwise": ClockCounterClockwise,
  "cloud-arrow-up": CloudArrowUp,
  cloudoff: CloudSlash,
  copy: Copy,
  cursor: Cursor,
  desktop: Desktop,
  device: DeviceMobile,
  "device-mobile": DeviceMobile,
  "device-tablet": DeviceTablet,
  devices: Devices,
  "dots-six-vertical": DotsSixVertical,
  "dots-three": DotsThree,
  ear: Ear,
  end: PhoneDisconnect,
  gear: Gear,
  globe: Globe,
  "globe-hemisphere-west": GlobeHemisphereWest,
  "hand-waving": HandWaving,
  home: House,
  house: HouseSimple,
  image: Image,
  images: Images,
  info: Info,
  laptop: Laptop,
  link: Link,
  list: ListChecks,
  "list-checks": ListChecks,
  "list-magnifying-glass": ListMagnifyingGlass,
  lists: ListChecks,
  lock: LockSimple,
  look: Palette,
  "magnifying-glass": MagnifyingGlass,
  mail: EnvelopeSimple,
  mic: Microphone,
  micoff: MicrophoneSlash,
  microphone: Microphone,
  moon: Moon,
  mute: MicrophoneSlash,
  next: CaretRight,
  open: ArrowSquareOut,
  "paint-brush-broad": PaintBrushBroad,
  palette: Palette,
  pen: PencilSimple,
  "pencil-simple": PencilSimple,
  pin: PushPin,
  plus: Plus,
  power: Power,
  "push-pin": PushPin,
  "puzzle-piece": PuzzlePiece,
  question: Question,
  receipt: Receipt,
  reply: ArrowBendUpLeft,
  reset: ArrowCounterClockwise,
  save: FloppyDisk,
  search: MagnifyingGlass,
  send: ArrowUp,
  "shield-check": ShieldCheck,
  shuffle: Shuffle,
  sliders: Sliders,
  snooze: ClockCountdown,
  sparkle: Sparkle,
  speaker: SpeakerHigh,
  "speaker-high": SpeakerHigh,
  "speaker-slash": SpeakerSlash,
  sun: Sun,
  tablet: DeviceTablet,
  textaa: TextAa,
  timeline: ClockCounterClockwise,
  timer: Timer,
  "toggle-left": ToggleLeft,
  trash: Trash,
  up: ArrowUp,
  user: UserCircle,
  "user-circle": UserCircle,
  users: Users,
  vibrate: Vibrate,
  warn: Warning,
  warning: Warning,
  wifioff: WifiSlash,
  work: Hourglass,
  x: X,
};

// Sorted as the page sorts them.
const setNames = Object.keys(set).sort();

export const TheSet: Story = {
  name: "The set",
  render: () => (
    // The page draws the set in light only: it is the same in dark.
    <div className="light text-text">
      <OnPlain>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(92px,1fr))] gap-x-2 gap-y-3">
          {setNames.map((name) => {
            const glyph = set[name] as PhosphorIcon;
            return (
              <div
                key={name}
                className="flex min-w-[0] flex-col items-center gap-2 text-center"
              >
                <Icon icon={glyph} />
                <span className="[overflow-wrap:anywhere] text-text-2 [font:500_11px/14px_var(--font-sans)]">
                  {name}
                </span>
              </div>
            );
          })}
        </div>
      </OnPlain>
    </div>
  ),
};

function Boxes({ withBadge }: { withBadge?: boolean }) {
  return (
    <Cells>
      <Cell caption="Small">
        <IconBox>
          <Icon icon={Bell} small />
        </IconBox>
      </Cell>
      <Cell caption="Small, accent">
        <IconBox accent>
          <Icon icon={Bell} small />
        </IconBox>
      </Cell>
      <Cell caption="Large">
        <IconBox large>
          <Icon icon={Timer} />
        </IconBox>
      </Cell>
      <Cell caption="Large, accent">
        <IconBox large accent>
          <Icon icon={Timer} />
        </IconBox>
      </Cell>
      <Cell caption="Chosen">
        <IconBox large selected>
          <Icon icon={ListChecks} />
        </IconBox>
      </Cell>
      {withBadge ? (
        <Cell caption="With a badge">
          <Badged count badge={<Count value={3} />}>
            <IconBox large accent>
              <Icon icon={ClipboardText} />
            </IconBox>
          </Badged>
        </Cell>
      ) : null}
      <Cell caption="Symbol">
        <IconSymbol>
          <Icon icon={Microphone} />
        </IconSymbol>
      </Cell>
    </Cells>
  );
}

function Compact({ children }: { children: ReactNode }) {
  return <div className="compact">{children}</div>;
}

export const TheIconBoxAndTheSymbol: Story = {
  name: "The icon box and the symbol",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Boxes withBadge />
      </OnGlass>
      <Compact>
        <OnPlain>
          <Boxes />
        </OnPlain>
      </Compact>
    </div>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-wrap items-center gap-3">
        <Icon icon={Bell} />
        <Icon icon={Bell} small />
        <Icon icon={Gear} tone="accent" />
        <Icon icon={Trash} tone="danger" />
        <IconBox>
          <Icon icon={Bell} small />
        </IconBox>
        <IconBox large accent>
          <Icon icon={Timer} />
        </IconBox>
        <IconBox large selected>
          <Icon icon={ListChecks} />
        </IconBox>
        <IconSymbol>
          <Icon icon={Microphone} />
        </IconSymbol>
      </div>
    </StoryGrid>
  ),
};

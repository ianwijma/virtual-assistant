import {
  Alarm,
  ArrowCounterClockwise,
  ArrowRight,
  ArrowUp,
  Bell,
  Brain,
  Briefcase,
  CaretDown,
  CaretLeft,
  CaretRight,
  ChatCircle,
  ChatCircleText,
  Check,
  ClipboardText,
  Clock,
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
  Envelope,
  Eye,
  FloppyDisk,
  Gear,
  Globe,
  HandWaving,
  House,
  Image,
  Info,
  Laptop,
  Link,
  List,
  ListChecks,
  Lock,
  MagnifyingGlass,
  Microphone,
  MicrophoneSlash,
  Moon,
  PaintBrushBroad,
  Palette,
  PencilSimple,
  PhoneDisconnect,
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
  Sun,
  TextAa,
  Timer,
  ToggleLeft,
  Trash,
  User,
  Users,
  Vibrate,
  Warning,
  WifiSlash,
  X,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { Badged, Count } from "../badge/Badge";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Icon, IconBox, IconSymbol } from "./Icon";

const meta: Meta<typeof Icon> = { title: "Core/Icon", component: Icon };
export default meta;
type Story = StoryObj<typeof Icon>;

const cell = "flex flex-col items-start gap-2";
const cells = "flex flex-wrap items-start gap-6";

function Cell({
  caption,
  children,
}: {
  caption: string;
  children: React.ReactNode;
}) {
  return (
    <figure className={cell}>
      {children}
      <figcaption className="type-label text-text-2">{caption}</figcaption>
    </figure>
  );
}

export const SizesAndColour: Story = {
  name: "Sizes and colour",
  render: () => (
    <div className="flex flex-col gap-6">
      <div className={cells}>
        <Cell caption="Roomy: 22 and 18">
          <span className="flex items-center gap-[10px]">
            <Icon icon={Bell} />
            <Icon icon={Bell} small />
          </span>
        </Cell>
        <Cell caption="Compact: 16 and 14">
          <span className="compact flex items-center gap-[10px]">
            <Icon icon={Bell} />
            <Icon icon={Bell} small />
          </span>
        </Cell>
        <Cell caption="Text colour">
          <span className="flex items-center gap-[10px]">
            <Icon icon={Clock} />
            <span className="type-label">Beside a word</span>
          </span>
        </Cell>
        <Cell caption="Secondary text">
          <span className="flex items-center gap-[10px] text-text-2">
            <Icon icon={Clock} />
            <span className="type-label">Secondary</span>
          </span>
        </Cell>
        <Cell caption="Disabled">
          <span className="flex items-center gap-[10px] text-text-3">
            <Icon icon={Clock} />
            <span className="type-label">Disabled</span>
          </span>
        </Cell>
      </div>
      <div className={cells}>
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
      </div>
    </div>
  ),
};

const set = {
  Alarm,
  ArrowCounterClockwise,
  ArrowRight,
  ArrowUp,
  Bell,
  Brain,
  Briefcase,
  CaretDown,
  CaretLeft,
  CaretRight,
  ChatCircle,
  ChatCircleText,
  Check,
  ClipboardText,
  Clock,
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
  Envelope,
  Eye,
  FloppyDisk,
  Gear,
  Globe,
  HandWaving,
  House,
  Image,
  Info,
  Laptop,
  Link,
  List,
  ListChecks,
  Lock,
  MagnifyingGlass,
  Microphone,
  MicrophoneSlash,
  Moon,
  PaintBrushBroad,
  Palette,
  PencilSimple,
  PhoneDisconnect,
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
  Sun,
  TextAa,
  Timer,
  ToggleLeft,
  Trash,
  User,
  Users,
  Vibrate,
  Warning,
  WifiSlash,
  X,
};

export const TheSet: Story = {
  name: "The set",
  render: () => (
    <Surface className="grid grid-cols-[repeat(auto-fill,minmax(92px,1fr))] gap-x-2 gap-y-3 p-pad">
      {Object.entries(set).map(([name, glyph]) => (
        <div
          key={name}
          className="flex min-w-0 flex-col items-center gap-2 text-center"
        >
          <Icon icon={glyph} />
          <span className="[overflow-wrap:anywhere] text-text-2 [font:500_11px/14px_var(--font-sans)]">
            {name}
          </span>
        </div>
      ))}
    </Surface>
  ),
};

function Boxes({ withBadge }: { withBadge?: boolean }) {
  return (
    <div className={cells}>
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
          <Icon icon={List} />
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
    </div>
  );
}

export const TheIconBoxAndTheSymbol: Story = {
  name: "The icon box and the symbol",
  render: () => (
    <div className="flex flex-col gap-6">
      <Boxes withBadge />
      <Surface className="compact p-pad">
        <Boxes />
      </Surface>
      <Backdrop className="rounded-lg p-6">
        <Glass className="p-pad">
          <div className={cells}>
            <IconBox accent>
              <Icon icon={Bell} small />
            </IconBox>
            <IconBox large accent>
              <Icon icon={Timer} />
            </IconBox>
            <IconSymbol>
              <Icon icon={Microphone} />
            </IconSymbol>
          </div>
        </Glass>
      </Backdrop>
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
          <Icon icon={List} />
        </IconBox>
        <IconSymbol>
          <Icon icon={Microphone} />
        </IconSymbol>
      </div>
    </StoryGrid>
  ),
};

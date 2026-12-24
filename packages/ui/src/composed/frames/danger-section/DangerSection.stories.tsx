import {
  ArrowCounterClockwise,
  ChatCircle,
  ClockCounterClockwise,
  House,
  Sparkle,
  Trash,
  Users,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { Cell } from "../../../core/story/stories";
import { Glass } from "../../../core/surface/Surface";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { SaveBar } from "../save-bar/SaveBar";
import { SettingsGroup } from "../settings-group/SettingsGroup";
import { stillStates } from "../story/stillStates";
import { Stage } from "../story/Viewport";
import { TabBar } from "../tab-bar/TabBar";
import {
  type DangerAction,
  DangerSection,
  type DangerSectionProps,
} from "./DangerSection";

const meta: Meta<typeof DangerSection> = {
  title: "Composed/Danger section",
  component: DangerSection,
  decorators: [stillStates],
};
export default meta;
type Story = StoryObj<typeof DangerSection>;

const reset: DangerAction = {
  id: "reset",
  icon: <Icon icon={ArrowCounterClockwise} />,
  title: "Reset this device",
  summary: "Erases its settings and sets it up again.",
  consequence:
    "This device forgets its name, its settings and the Wi-Fi. It restarts and asks to be set up again. The rest of the household is not touched.",
  word: "Reset",
  workingLine: "Resetting this device. This takes a moment.",
  doneNote: (
    <>
      <b className="[font-weight:600]">Reset started.</b> The device is
      restarting and will ask to be set up again.
    </>
  ),
};
const remove: DangerAction = {
  id: "remove",
  icon: <Icon icon={Users} />,
  title: "Remove from the household",
  summary: "Juno stops listening on this device.",
  consequence:
    "This device leaves the household. It no longer hears Juno or shows its lists. It can be added again later with a new code.",
  word: "Remove",
};
const gallery: DangerAction = {
  id: "gallery",
  icon: <Icon icon={Trash} />,
  title: "Remove this gallery",
  summary: "Deletes the gallery. The photos stay where they are.",
  consequence: "Deletes the gallery. The photos stay where they are.",
  word: "Remove",
};
const all = [reset, remove, gallery];
const notTouched = "These cannot be undone.";

function Danger(props: Partial<DangerSectionProps>) {
  return <DangerSection actions={all} {...props} />;
}

// A figure on the plain page, with its name under it.
function Fig({
  caption,
  width = 440,
  typing,
  children,
}: {
  caption: string;
  width?: number;
  /** The field of the open section has the focus, as it does when the section opens. */
  typing?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      className="w-full"
      style={{ maxWidth: width }}
      data-focus={typing ? "typing" : undefined}
    >
      <Cell caption={caption}>
        <div className="w-full">{children}</div>
      </Cell>
    </div>
  );
}

function Stack({
  gap = "gap-4",
  children,
}: {
  gap?: string;
  children: ReactNode;
}) {
  return <div className={cx("flex w-full flex-col", gap)}>{children}</div>;
}

// A small screen with no glass: the page's own `.slice`.
function Slice({
  width,
  height,
  children,
}: {
  width: number;
  height: number;
  children: ReactNode;
}) {
  return (
    <div
      className="relative max-w-full flex-none overflow-hidden rounded-lg border border-solid border-line bg-bg"
      style={{ width, height }}
    >
      {children}
    </div>
  );
}

// The page's `.demo` on a plain surface, holding a stack of figures.
function PlainStage({ gap, children }: { gap?: string; children: ReactNode }) {
  return (
    <Stage ground="plain">
      <Stack gap={gap}>{children}</Stack>
    </Stage>
  );
}

function AtRest() {
  return (
    <PlainStage>
      <Fig caption="Three actions, at rest">
        <Danger sentence={notTouched} />
      </Fig>
    </PlainStage>
  );
}

function Grows() {
  return (
    <PlainStage gap="gap-5">
      <Fig caption="1. At rest">
        <Danger sentence={notTouched} />
      </Fig>
      <Fig caption="2. After a touch on Reset this device: its row has grown; the field is empty, the button is off">
        <Danger sentence={notTouched} defaultOpenId="reset" />
      </Fig>
    </PlainStage>
  );
}

function Typing() {
  const only = [reset];
  return (
    <PlainStage>
      <Fig typing caption="Open, the cursor in the empty field">
        <Danger actions={only} defaultOpenId="reset" />
      </Fig>
      <Fig
        typing
        caption="Typed wrong: error outline and one line, the button still off"
      >
        <Danger actions={only} defaultOpenId="reset" defaultTyped="Reboot" />
      </Fig>
      <Fig typing caption="Typed right: the button is live, in the danger fill">
        <Danger actions={only} defaultOpenId="reset" defaultTyped="Reset" />
      </Fig>
    </PlainStage>
  );
}

function Working() {
  return (
    <PlainStage>
      <Fig caption="Working">
        <Danger
          actions={[{ ...reset, status: "working" }]}
          defaultOpenId="reset"
          defaultTyped="Reset"
        />
      </Fig>
      <Fig caption="Done: what followed, in words">
        <Danger actions={[{ ...reset, status: "done" }, remove]} />
      </Fig>
    </PlainStage>
  );
}

function Failed() {
  return (
    <PlainStage>
      <Fig caption="It did not work: one line says why, the button stays live">
        <Danger
          actions={[
            {
              ...reset,
              errorLine: "Home cannot be reached. Nothing was cleared.",
            },
          ]}
          defaultOpenId="reset"
          defaultTyped="Reset"
        />
      </Fig>
    </PlainStage>
  );
}

function OnlyOne() {
  return (
    <PlainStage>
      <Fig caption="The second action open; the first and the third in place">
        <Danger sentence={notTouched} defaultOpenId="remove" />
      </Fig>
    </PlainStage>
  );
}

function NarrowAndWide() {
  return (
    <PlainStage>
      <Fig typing caption="Wide: 640" width={640}>
        <Danger defaultOpenId="reset" defaultTyped="Reset" />
      </Fig>
      <Fig typing caption="Narrow: 300" width={300}>
        <Danger defaultOpenId="reset" defaultTyped="Reset" />
      </Fig>
    </PlainStage>
  );
}

const areas = [
  { key: "overview", label: "Overview", icon: House },
  { key: "juno", label: "Juno", icon: Sparkle },
  { key: "timeline", label: "Timeline", icon: ClockCounterClockwise },
  { key: "chat", label: "Chat", icon: ChatCircle },
];

function WithUnsaved() {
  return (
    <Stage ground="bare">
      <Slice width={340} height={700}>
        <div className="flex flex-col px-4 pt-3 pb-[calc(var(--control-h-sm)+var(--s-4)+2px+var(--s-6)+var(--s-3)+74px)]">
          <SettingsGroup heading="Wake word">
            <Setting
              title="Listen for the wake word"
              description="Juno answers to Hey Juno."
              changed
            >
              <Toggle aria-label="Listen for the wake word" defaultChecked />
            </Setting>
            <Setting title="Show timers" description="Under the clock." changed>
              <Toggle aria-label="Show timers" defaultChecked />
            </Setting>
          </SettingsGroup>
          <div className="h-4" />
          <div data-focus="typing">
            <Danger
              actions={[reset]}
              defaultOpenId="reset"
              defaultTyped="Reset"
            />
          </div>
        </div>
        <TabBar
          areas={areas}
          openKey="overview"
          className="absolute inset-x-2 bottom-3"
        />
        <SaveBar changeCount={2} className="absolute inset-x-3 bottom-[82px]" />
      </Slice>
    </Stage>
  );
}

// The focus is drawn on the part the caption names, with the pointer-state addon.
const focusParameters = {
  pseudo: {
    focusVisible: [
      '[data-focus="row"] button',
      '[data-focus="keep"] [role="group"] button:nth-of-type(1)',
      '[data-focus="danger"] [role="group"] button:nth-of-type(2)',
    ],
    focusWithin: [
      '[data-focus="field"] [data-danger-field] > div > div',
      '[data-focus="typing"] [data-danger-field] > div > div',
    ],
  },
};

function KeyboardFocus() {
  const only = [reset];
  return (
    <Stage ground="plain">
      <div className="flex flex-wrap items-start gap-4">
        <div data-focus="row" className="w-[300px]">
          <Fig caption="Row: open with Enter" width={300}>
            <Danger heading={null} actions={only} />
          </Fig>
        </div>
        <div data-focus="field" className="w-[300px]">
          <Fig caption="Field, when it opens" width={300}>
            <Danger heading={null} actions={only} defaultOpenId="reset" />
          </Fig>
        </div>
        <div data-focus="keep" className="w-[300px]">
          <Fig caption="Then Keep" width={300}>
            <Danger
              heading={null}
              actions={only}
              defaultOpenId="reset"
              defaultTyped="Reset"
            />
          </Fig>
        </div>
        <div data-focus="danger" className="w-[300px]">
          <Fig caption="Then the danger button" width={300}>
            <Danger
              heading={null}
              actions={only}
              defaultOpenId="reset"
              defaultTyped="Reset"
            />
          </Fig>
        </div>
      </div>
    </Stage>
  );
}

function Density() {
  return (
    <>
      <PlainStage>
        <Fig typing caption="Roomy">
          <Danger defaultOpenId="reset" defaultTyped="Reset" />
        </Fig>
      </PlainStage>
      <div className="compact w-full">
        <PlainStage>
          <Fig typing caption="Compact">
            <Danger defaultOpenId="reset" defaultTyped="Reset" />
          </Fig>
        </PlainStage>
      </div>
    </>
  );
}

function TabletAndVoice() {
  const two = [reset, remove];
  return (
    <Stage ground="bare">
      <div className="flex flex-wrap items-start gap-4">
        <Slice width={360} height={470}>
          <div className="px-4 pt-3">
            <Danger actions={two} defaultOpenId="reset" />
          </div>
        </Slice>
        <Glass thick className="flex w-[360px] max-w-full flex-col gap-3 p-3">
          <div data-focus="typing">
            <Danger actions={two} defaultOpenId="reset" defaultTyped="Reset" />
          </div>
        </Glass>
      </div>
    </Stage>
  );
}

function Quiet() {
  return (
    <PlainStage>
      <Fig caption="Quiet rows">
        <Danger sentence={notTouched} />
      </Fig>
    </PlainStage>
  );
}

function Matched() {
  return (
    <PlainStage>
      <Fig typing caption='Typed "reset" in small letters: the button is live'>
        <Danger actions={[reset]} defaultOpenId="reset" defaultTyped="reset" />
      </Fig>
    </PlainStage>
  );
}

function Disabled() {
  return (
    <PlainStage>
      <Fig caption="The second action greyed: it cannot be opened, its line says why">
        <Danger
          sentence={notTouched}
          actions={[
            reset,
            { ...remove, summary: "Needs home", disabled: true },
          ]}
        />
      </Fig>
    </PlainStage>
  );
}

const sections: [string, () => ReactNode][] = [
  ["At rest", AtRest],
  ["A touch grows the row into a section", Grows],
  ["Typing the word", Typing],
  ["Working, and what follows", Working],
  ["It did not work", Failed],
  ["Only one open at a time", OnlyOne],
  ["Narrow and wide", NarrowAndWide],
  ["With unsaved changes on the page", WithUnsaved],
  ["Keyboard focus order", KeyboardFocus],
  ["Roomy and compact", Density],
  ["On the voice page's settings and on the tablet", TabletAndVoice],
  ["Quiet rows", Quiet],
  ["How exactly the word is matched", Matched],
  ["A disabled action", Disabled],
];

export const WholePage: Story = {
  name: "Whole page",
  parameters: focusParameters,
  render: () => (
    <div className="flex w-[880px] max-w-full flex-col gap-8">
      {sections.map(([title, Section]) => (
        <section key={title} className="flex flex-col gap-3">
          <h3 className="m-[0] type-body-strong">{title}</h3>
          <Section />
        </section>
      ))}
    </div>
  ),
};

export const AtRestStory: Story = { name: "At rest", render: AtRest };
export const ATouchGrowsTheRow: Story = {
  name: "A touch grows the row into a section",
  render: Grows,
};
export const TypingTheWord: Story = {
  name: "Typing the word",
  parameters: focusParameters,
  render: Typing,
};
export const WorkingAndWhatFollows: Story = {
  name: "Working, and what follows",
  render: Working,
};
export const ItDidNotWork: Story = { name: "It did not work", render: Failed };
export const OnlyOneOpen: Story = {
  name: "Only one open at a time",
  render: OnlyOne,
};
export const NarrowAndWideStory: Story = {
  name: "Narrow and wide",
  parameters: focusParameters,
  render: NarrowAndWide,
};
export const WithUnsavedChanges: Story = {
  name: "With unsaved changes on the page",
  parameters: focusParameters,
  render: WithUnsaved,
};
export const KeyboardFocusOrder: Story = {
  name: "Keyboard focus order",
  parameters: focusParameters,
  render: KeyboardFocus,
};
export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  parameters: focusParameters,
  render: Density,
};
export const VoicePageAndTablet: Story = {
  name: "On the voice page's settings and on the tablet",
  parameters: focusParameters,
  render: TabletAndVoice,
};
export const QuietRows: Story = { name: "Quiet rows", render: Quiet };
export const ADisabledAction: Story = {
  name: "A disabled action",
  render: Disabled,
};
export const HowTheWordIsMatched: Story = {
  name: "How exactly the word is matched",
  parameters: focusParameters,
  render: Matched,
};

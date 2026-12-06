import { DeviceTablet, SpeakerHigh, SpeakerSlash } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Field } from "../../../core/field/Field";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { RowChevron, RowValue } from "../../../core/row/Row";
import { Segmented } from "../../../core/segmented/Segmented";
import { cx } from "../../../core/shared/hooks";
import { Select } from "../../../core/select/Select";
import { Slider } from "../../../core/slider/Slider";
import { Cell } from "../../../core/story/stories";
import { Glass } from "../../../core/surface/Surface";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { PageHead } from "../page-head/PageHead";
import { SaveBar } from "../save-bar/SaveBar";
import { Stage } from "../story/Viewport";
import { stillStates } from "../story/stillStates";
import {
  HouseholdTag,
  LaterTag,
  SettingsField,
  SettingsGrid,
  SettingsGroup,
  SettingsLine,
  WaitingToSend,
} from "./SettingsGroup";

const meta: Meta<typeof SettingsGroup> = {
  title: "Composed/Settings group",
  component: SettingsGroup,
  decorators: [stillStates],
};
export default meta;
type Story = StoryObj<typeof SettingsGroup>;

const touch = () => {};
const quote = "Juno answers to “Hey Juno”.";
const phrases = [
  { value: "hey-juno", label: "Hey Juno" },
  { value: "ok-juno", label: "OK Juno" },
];
const rooms = [
  { value: "kitchen", label: "Kitchen" },
  { value: "hall", label: "Hall" },
];
const models = [
  { value: "small", label: "Local model (small)" },
  { value: "large", label: "Local model (large)" },
];
const clock = [
  { value: "12", label: "12-hour" },
  { value: "24", label: "24-hour" },
];

// The name stays on one line; a tag after it drops under it when there is no room.
// A drill row with a second line carries its name in strong weight.
function Title({
  strong,
  children,
}: {
  strong?: boolean;
  children: ReactNode;
}) {
  return (
    <span
      className={cx(
        "flex min-w-[0] flex-wrap items-center gap-x-2 whitespace-nowrap",
        strong && "type-body-strong",
      )}
    >
      {children}
    </span>
  );
}

// One line of each kind. The props say what the page changes in it.
function Switch({
  title,
  description,
  on = true,
  changed,
  disabled,
}: {
  title: ReactNode;
  description?: ReactNode;
  on?: boolean;
  changed?: boolean;
  disabled?: boolean;
}) {
  return (
    <Setting
      title={typeof title === "string" ? title : <Title>{title}</Title>}
      description={description}
      changed={changed}
      disabled={disabled}
    >
      <Toggle
        aria-label={typeof title === "string" ? title : "Setting"}
        defaultChecked={on}
        disabled={disabled}
      />
    </Setting>
  );
}

function Drill({
  title,
  value,
  description,
  changed,
  disabled,
}: {
  title: ReactNode;
  value: string;
  description?: ReactNode;
  changed?: boolean;
  disabled?: boolean;
}) {
  return (
    <Setting
      title={<Title strong={Boolean(description)}>{title}</Title>}
      description={description}
      changed={changed}
      disabled={disabled}
      onClick={touch}
    >
      <RowValue>{value}</RowValue>
      <RowChevron />
    </Setting>
  );
}

function Phrase({
  changed,
  waiting,
}: {
  changed?: boolean;
  waiting?: boolean;
}) {
  return (
    <SettingsLine waiting={waiting}>
      <Select
        label="Phrase"
        changed={changed}
        options={phrases}
        defaultValue="hey-juno"
      />
    </SettingsLine>
  );
}

function Volume({
  label = "Volume",
  changed,
  disabled,
  tag,
}: {
  label?: string;
  changed?: boolean;
  disabled?: boolean;
  tag?: ReactNode;
}) {
  return (
    <SettingsLine>
      <SettingsField label={label} changed={changed} tag={tag}>
        <Slider
          aria-label={label}
          defaultValue={60}
          disabled={disabled}
          lowIcon={<Icon icon={SpeakerSlash} small />}
          highIcon={<Icon icon={SpeakerHigh} small />}
        />
      </SettingsField>
    </SettingsLine>
  );
}

function ClockLine({
  tag,
  changed,
  value = "24",
}: {
  tag?: ReactNode;
  changed?: boolean;
  value?: string;
}) {
  return (
    <SettingsLine>
      <SettingsField label="Clock" tag={tag} changed={changed}>
        <Segmented
          block
          aria-label="Clock"
          options={clock}
          defaultValue={value}
        />
      </SettingsField>
    </SettingsLine>
  );
}

function AddressLine({ label = "Home address" }: { label?: string }) {
  return (
    <SettingsLine>
      <Field label={label} readOnly copyable defaultValue="juno.home.local" />
    </SettingsLine>
  );
}

// A figure on the plain page, with its name under it.
function Fig({
  caption,
  width,
  children,
}: {
  caption: string;
  width?: number;
  children: ReactNode;
}) {
  return (
    <div className="w-full" style={{ maxWidth: width }}>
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

// The page's `.demo` on a plain surface, holding a stack of figures.
function PlainStage({ gap, children }: { gap?: string; children: ReactNode }) {
  return (
    <Stage ground="plain">
      <Stack gap={gap}>{children}</Stack>
    </Stage>
  );
}

function Kinds() {
  return (
    <PlainStage>
      <Fig caption="Toggle: on and off">
        <SettingsGroup heading="Toggle">
          <Switch title="Listen for the wake word" description={quote} />
          <Switch title="Dim the screen at night" on={false} />
        </SettingsGroup>
      </Fig>
      <Fig caption="A value with a chevron">
        <SettingsGroup heading="Value that opens a page">
          <Drill title="Dim at night" value="22:00 to 07:00" />
          <Drill title="Language" value="English" />
          <Drill
            title="People who may use it"
            description="Maya, Sam and Noor"
            value="3 people"
          />
        </SettingsGroup>
      </Fig>
      <Fig caption="Select, segmented control, slider">
        <SettingsGroup heading="Select, segmented, slider">
          <SettingsLine>
            <Select
              label="Speech model"
              options={models}
              defaultValue="small"
            />
          </SettingsLine>
          <SettingsLine>
            <SettingsField label="Clock">
              <Segmented
                block
                aria-label="Clock"
                options={clock}
                defaultValue="12"
              />
            </SettingsField>
          </SettingsLine>
          <Volume />
        </SettingsGroup>
      </Fig>
      <Fig caption="A text field and a read-only value, with copy">
        <SettingsGroup heading="Text and read-only">
          <SettingsLine>
            <Field
              label="Name of this device"
              hint="Shown in the list of devices."
              defaultValue="Kitchen tablet"
            />
          </SettingsLine>
          <AddressLine />
        </SettingsGroup>
      </Fig>
    </PlainStage>
  );
}

function WakeWordGroup({ onGlass }: { onGlass?: boolean }) {
  return (
    <SettingsGroup
      heading="Wake word"
      sentence="How Juno knows you are talking to it."
      onGlass={onGlass}
    >
      <Switch title="Listen for the wake word" description={quote} changed />
      <Phrase />
      <Volume label="Sensitivity" changed />
    </SettingsGroup>
  );
}

function IdleGroup() {
  return (
    <SettingsGroup
      heading="Idle screen"
      sentence="What the tablet shows when nobody is near it."
    >
      <Switch
        title="Show timers on the idle screen"
        description="Under the clock."
      />
      <ClockLine />
      <Drill title="Dim at night" value="22:00 to 07:00" />
      <Switch
        title={
          <>
            Show photos
            <LaterTag />
          </>
        }
        description="From the household album."
        on={false}
        disabled
      />
    </SettingsGroup>
  );
}

function AsUsed() {
  return (
    <PlainStage gap="gap-4">
      <WakeWordGroup />
      <IdleGroup />
    </PlainStage>
  );
}

function States() {
  return (
    <PlainStage>
      <Fig caption="Changed, on each kind">
        <SettingsGroup heading="Changed">
          <Switch
            title="Listen for the wake word"
            description={quote}
            changed
          />
          <Drill title="Dim at night" value="21:00 to 07:00" changed />
          <Phrase changed />
          <Volume label="Sensitivity" changed />
          <SettingsLine>
            <Field
              label="Name of this device"
              changed
              defaultValue="Kitchen tablet"
            />
          </SettingsLine>
        </SettingsGroup>
      </Fig>
      <Fig caption="Follows the household">
        <SettingsGroup heading="Follows the household">
          <Switch
            title={
              <>
                Show timers on the idle screen
                <HouseholdTag />
              </>
            }
            description="Under the clock."
          />
          <Drill
            title={
              <>
                Language
                <HouseholdTag />
              </>
            }
            value="English"
          />
          <ClockLine tag={<HouseholdTag />} />
        </SettingsGroup>
      </Fig>
      <Fig caption="Disabled with Later">
        <SettingsGroup heading="Not available yet">
          <Switch
            title={
              <>
                Show photos
                <LaterTag />
              </>
            }
            description="From the household album."
            on={false}
            disabled
          />
          <Drill
            title={
              <>
                Photo album
                <LaterTag />
              </>
            }
            value="None"
            disabled
          />
          <Volume label="Volume" tag={<LaterTag />} disabled />
        </SettingsGroup>
      </Fig>
      <Fig caption="Error under the field, read-only">
        <SettingsGroup heading="Error and read-only">
          <SettingsLine>
            <Field
              label="Name of this device"
              defaultValue="Kitchen tablet, hall, and the very long name that is not allowed here"
              message="Use up to 24 characters."
            />
          </SettingsLine>
          <AddressLine />
          <SettingsLine>
            <Field
              label="Device code"
              readOnly
              copyable
              defaultValue="K7M2-9QX4"
            />
          </SettingsLine>
        </SettingsGroup>
      </Fig>
    </PlainStage>
  );
}

function Waiting() {
  return (
    <PlainStage>
      <Fig caption="The second line takes the place of the setting's own second line">
        <SettingsGroup heading="Waiting to send">
          <Switch title="Listen for the wake word" description={quote} />
          <Switch
            title="Show timers on the idle screen"
            description={<WaitingToSend />}
          />
          <Drill
            title="Dim at night"
            description={<WaitingToSend />}
            value="22:00 to 07:00"
          />
          <Phrase waiting />
        </SettingsGroup>
      </Fig>
    </PlainStage>
  );
}

function NetworkGroup({
  heading,
  sentence,
}: {
  heading: string;
  sentence: string;
}) {
  return (
    <SettingsGroup heading={heading} sentence={sentence}>
      <SettingsGrid>
        <Field label="Name of this device" defaultValue="Kitchen tablet" />
        <Select label="Room" options={rooms} defaultValue="kitchen" />
        <Field
          label="Home address"
          readOnly
          copyable
          defaultValue="juno.home.local"
        />
        <Select
          label="Speech model"
          changed
          options={models}
          defaultValue="small"
        />
      </SettingsGrid>
      <Switch title="Keep working when home is out of reach" />
    </SettingsGroup>
  );
}

function Columns() {
  return (
    <PlainStage>
      <Fig caption="Two columns, 600 wide" width={600}>
        <NetworkGroup
          heading="Network, two columns"
          sentence="Wide: the fields sit side by side."
        />
      </Fig>
      <Fig caption="One column, 340 wide" width={340}>
        <NetworkGroup
          heading="Network, one column"
          sentence="Narrow: the same fields, one under another."
        />
      </Fig>
    </PlainStage>
  );
}

function GlassAndPlain() {
  return (
    <>
      <PlainStage>
        <Fig caption="On the plain page" width={420}>
          <WakeWordGroup />
        </Fig>
      </PlainStage>
      <Stage>
        <Stack>
          <Glass thick className="flex w-[420px] max-w-full flex-col gap-3 p-3">
            <WakeWordGroup onGlass />
            <SettingsGroup heading="Idle screen" onGlass>
              <Switch
                title={
                  <>
                    Show timers on the idle screen
                    <HouseholdTag />
                  </>
                }
              />
              <ClockLine />
              <AddressLine />
            </SettingsGroup>
          </Glass>
        </Stack>
      </Stage>
    </>
  );
}

function OnSettingsPage() {
  return (
    <Stage ground="bare">
      <div className="relative h-[700px] w-[680px] max-w-full flex-none overflow-hidden rounded-lg border border-solid border-line bg-bg">
        <div className="flex flex-col px-4 pt-3 pb-[calc(var(--control-h-sm)+var(--s-4)+2px+var(--s-6)+var(--s-3))]">
          <PageHead
            path={["Devices", "Kitchen tablet"]}
            title="Kitchen tablet"
            sentence="How this tablet listens and what it shows when idle."
            leading={
              <IconBox large>
                <Icon icon={DeviceTablet} />
              </IconBox>
            }
            waitingCount={2}
          />
          <div className="flex flex-col gap-4">
            <WakeWordGroup />
            <IdleGroup />
            <SettingsGroup heading="This device">
              <AddressLine />
              <Drill title="Remove this device" value="" />
            </SettingsGroup>
          </div>
        </div>
        <SaveBar changeCount={2} className="absolute inset-x-3 bottom-3" />
      </div>
    </Stage>
  );
}

function Density() {
  return (
    <>
      <PlainStage>
        <Fig caption="Roomy" width={420}>
          <WakeWordGroup />
        </Fig>
      </PlainStage>
      <div className="compact w-full">
        <PlainStage>
          <Fig caption="Compact" width={420}>
            <WakeWordGroup />
          </Fig>
        </PlainStage>
      </div>
    </>
  );
}

const sections: [string, () => ReactNode][] = [
  ["Kinds of line", Kinds],
  ["A group as it is used", AsUsed],
  ["States", States],
  ["Waiting to send", Waiting],
  ["One column and two", Columns],
  ["On the page and inside glass", GlassAndPlain],
  ["On a settings page", OnSettingsPage],
  ["Roomy and compact", Density],
];

export const WholePage: Story = {
  name: "Whole page",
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

export const KindsOfLine: Story = { name: "Kinds of line", render: Kinds };
export const AGroupAsItIsUsed: Story = {
  name: "A group as it is used",
  render: AsUsed,
};
export const StatesOfALine: Story = { name: "States", render: States };
export const WaitingToSendLine: Story = {
  name: "Waiting to send",
  render: Waiting,
};
export const OneColumnAndTwo: Story = {
  name: "One column and two",
  render: Columns,
};
export const OnThePageAndInsideGlass: Story = {
  name: "On the page and inside glass",
  render: GlassAndPlain,
};
export const OnASettingsPage: Story = {
  name: "On a settings page",
  render: OnSettingsPage,
};
export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: Density,
};

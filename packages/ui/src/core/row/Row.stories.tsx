import {
  ArrowCounterClockwise,
  Bell,
  Clipboard,
  Desktop,
  ListChecks,
  Sparkle,
  DeviceTablet,
  TextAa,
  Timer,
  Trash,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Avatar } from "../avatar/Avatar";
import { Count } from "../badge/Badge";
import { Button } from "../button/Button";
import { Checkbox } from "../checkbox/Checkbox";
import { Chip } from "../chip/Chip";
import { Icon, IconBox } from "../icon/Icon";
import { Keys } from "../key/Key";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Swatch } from "../swatch/Swatch";
import { Toggle } from "../toggle/Toggle";
import {
  List,
  Row,
  RowChevron,
  type RowProps,
  RowNumber,
  RowTime,
  RowValue,
} from "./Row";

const meta: Meta<typeof Row> = { title: "Core/Row", component: Row };
export default meta;
type Story = StoryObj<typeof Row>;

const touch = () => {};

// The page puts the caption above the specimen.
function Cell({ caption, children }: { caption: string; children: ReactNode }) {
  return (
    <div className="flex min-w-[0] flex-col gap-1">
      <span className="type-caption text-text-2">{caption}</span>
      {children}
    </div>
  );
}

function Plain({ children }: { children: ReactNode }) {
  return (
    <Surface>
      <List>{children}</List>
    </Surface>
  );
}

function PlainRows() {
  return (
    <Plain>
      <Row
        onClick={touch}
        leading={<Icon icon={Timer} />}
        title="Pasta"
        description="7 minutes left"
        end={<RowNumber>07:12</RowNumber>}
      />
      <Row
        onClick={touch}
        leading={<Icon icon={ListChecks} />}
        title="Shopping list"
        description="Added by Sam, 4 items"
        end={
          <>
            <RowTime>2 min</RowTime>
            <RowChevron />
          </>
        }
      />
      <Row
        onClick={touch}
        selected
        leading={<Icon icon={Clipboard} />}
        title="Clipboard"
        description="Pasta, 8 minutes"
        end={<RowTime>now</RowTime>}
      />
    </Plain>
  );
}

function InsetRows() {
  return (
    <Surface>
      <List kind="inset">
        <Row
          onClick={touch}
          leading={<Icon icon={DeviceTablet} />}
          title="Kitchen tablet"
          description="Online"
          end={<RowChevron />}
        />
        <Row
          onClick={touch}
          selected
          leading={<Icon icon={DeviceTablet} />}
          title="Living room tablet"
          description="Online"
          end={<RowChevron />}
        />
        <Row
          onClick={touch}
          leading={<Icon icon={Desktop} />}
          title="Office desktop"
          description="Last seen 09:14"
          end={<RowChevron />}
        />
      </List>
    </Surface>
  );
}

function GlassRows() {
  return (
    <List kind="float">
      <Row
        float
        onClick={touch}
        leading={<Icon icon={Timer} />}
        title="Pasta"
        description="Ends at 18:40"
        end={<Button size="small">Pause</Button>}
      />
      <Row
        float
        fresh
        onClick={touch}
        leading={<Icon icon={Sparkle} />}
        title="Sam: add milk to the list?"
        description="Juno asks"
        end={
          <>
            <Button size="small">Add</Button>
            <Button size="small">No</Button>
          </>
        }
      />
      <Row
        float
        onClick={touch}
        leading={<Icon icon={Bell} />}
        title="Bin day is tomorrow"
        description="Reminder, 08:00"
        end={<RowTime>now</RowTime>}
      />
    </List>
  );
}

// The page shows every specimen over the backdrop.
function OnBackdrop({ children }: { children: ReactNode }) {
  return <Backdrop className="rounded-xl p-6">{children}</Backdrop>;
}

export const Lists: Story = {
  render: () => (
    <OnBackdrop>
      <div className="flex flex-col gap-4">
        <div className="flex flex-wrap items-start gap-4">
          <div className="min-w-[230px] flex-1">
            <Cell caption="Plain list, with lines">
              <div className="w-full">
                <PlainRows />
              </div>
            </Cell>
          </div>
          <div className="min-w-[230px] flex-1">
            <Cell caption="Inset list, a chosen row">
              <div className="w-full">
                <InsetRows />
              </div>
            </Cell>
          </div>
        </div>
        <Cell caption="Glass rows, stacked: a timer, a question and a reminder">
          <GlassRows />
        </Cell>
      </div>
    </OnBackdrop>
  ),
};

export const TheSettingsLine: Story = {
  name: "The settings line",
  render: () => (
    <OnBackdrop>
      <Plain>
        <Row
          leading={<Icon icon={TextAa} />}
          title="Chat text size"
          description="Medium"
          end={<Button size="small">Change</Button>}
        />
        <Row
          onClick={touch}
          title="Accent"
          end={
            <>
              <Swatch accent="ember" aria-hidden="true" tabIndex={-1} />
              <RowValue>Ember</RowValue>
              <RowChevron />
            </>
          }
        />
        <Row
          onClick={touch}
          changed
          title="Name of the assistant"
          description="Shown on every device"
          end={
            <>
              <RowValue>Juno</RowValue>
              <RowChevron />
            </>
          }
        />
      </Plain>
    </OnBackdrop>
  ),
};

function Pasta({ ...state }: Partial<RowProps>) {
  return (
    <Plain>
      <Row
        leading={<Icon icon={Timer} />}
        title="Pasta timer"
        description="7 minutes left"
        end={<RowNumber>07:12</RowNumber>}
        {...state}
      />
    </Plain>
  );
}

// Pointed at, pressed and focus are stills of the pointer and key states.
export const States: Story = {
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="active"]'],
      focusVisible: ['[data-state="focus"]'],
    },
  },
  render: () => (
    <OnBackdrop>
      <div className="flex flex-col gap-4">
        <div className="grid grid-cols-2 gap-x-4 gap-y-3">
          <Cell caption="Rest">
            <div className="w-full">
              <Pasta onClick={touch} />
            </div>
          </Cell>
          <Cell caption="Pointed at">
            <div className="w-full">
              <Pasta onClick={touch} data-state="hover" />
            </div>
          </Cell>
          <Cell caption="Pressed">
            <div className="w-full">
              <Pasta onClick={touch} data-state="active" />
            </div>
          </Cell>
          <Cell caption="Focus">
            <div className="w-full">
              <Pasta onClick={touch} data-state="focus" />
            </div>
          </Cell>
          <Cell caption="Selected">
            <div className="w-full">
              <Pasta onClick={touch} selected />
            </div>
          </Cell>
          <Cell caption="Dimmed (snoozed)">
            <div className="w-full">
              <Pasta onClick={touch} dimmed />
            </div>
          </Cell>
          <Cell caption="Disabled">
            <div className="w-full">
              <Pasta onClick={touch} disabled />
            </div>
          </Cell>
          <Cell caption="Changed">
            <div className="w-full">
              <Pasta changed />
            </div>
          </Cell>
          <Cell caption="Danger">
            <div className="w-full">
              <Plain>
                <Row
                  onClick={touch}
                  danger
                  leading={<Icon icon={Timer} />}
                  title="Pasta timer"
                  description="7 minutes left"
                />
              </Plain>
            </div>
          </Cell>
        </div>
        <div className="max-w-[520px]">
          <List kind="float">
            <FloatState title="Rest" />
            <FloatState title="Pointed at" data-state="hover" />
            <FloatState title="Pressed" data-state="active" />
            <FloatState title="Selected" selected />
            <FloatState
              title="New"
              description="A new notification"
              fresh
              end={<Button size="small">Mark as read</Button>}
            />
            <FloatState title="Focus" data-state="focus" />
          </List>
        </div>
      </div>
    </OnBackdrop>
  ),
};

function FloatState({
  title,
  description = "Floating glass row",
  ...state
}: Partial<RowProps> & { title: string }) {
  return (
    <Row
      float
      onClick={touch}
      leading={<Icon icon={Bell} />}
      title={title}
      description={description}
      {...state}
    />
  );
}

export const DangerousLines: Story = {
  name: "Dangerous lines",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnBackdrop>
        <Plain>
          <Row
            onClick={touch}
            danger
            leading={<Icon icon={ArrowCounterClockwise} />}
            title="Reset this device"
            description="Forgets its name and its saved copy"
          />
        </Plain>
      </OnBackdrop>
      <Backdrop className="rounded-xl p-6">
        <Glass thick className="p-2">
          <List kind="inset">
            <Row
              onClick={touch}
              danger
              leading={<Icon icon={Trash} />}
              title="Remove this device"
            />
            <Row
              onClick={touch}
              danger
              leading={<Icon icon={ArrowCounterClockwise} />}
              title="Reset this device"
            />
          </List>
        </Glass>
      </Backdrop>
    </div>
  ),
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <Backdrop className="compact rounded-xl p-6">
      <div className="flex flex-col gap-4">
        <PlainRows />
        <Plain>
          <Row
            inline
            selected
            onClick={touch}
            leading={<Icon icon={Timer} />}
            title="Pasta timer"
            description="7 minutes left"
            end={<RowNumber>07:12</RowNumber>}
          />
          <Row
            inline
            onClick={touch}
            leading={<Icon icon={ListChecks} />}
            title="Add milk"
            description="Shopping list"
            end={<RowTime>now</RowTime>}
          />
          <Row
            inline
            onClick={touch}
            leading={<Icon icon={Clipboard} />}
            title="Clipboard history"
            description="Ctrl Shift V"
          />
          <Row
            inline
            onClick={touch}
            leading={<Avatar size={24}>S</Avatar>}
            title="Sam"
            description="Mobile, online"
          />
        </Plain>
      </div>
    </Backdrop>
  ),
};

// The row takes the real parts of the other core components in its places.
export const WithOtherParts: Story = {
  name: "With other parts",
  render: () => (
    <div className="flex flex-col gap-6">
      <Plain>
        <Row
          leading={
            <IconBox>
              <Icon icon={Timer} small />
            </IconBox>
          }
          title="Pasta timer"
          description="Shown on the idle screen"
          end={<Toggle aria-label="Pasta timer" defaultChecked />}
        />
        <Row
          leading={<Checkbox aria-label="Milk" className="gap-[0px]!" />}
          title="Milk"
          end={<Chip>Fridge</Chip>}
        />
        <Row
          leading={<Avatar size={32}>S</Avatar>}
          title="Sam"
          description="Mobile, online"
          end={<Count value={3} />}
        />
        <Row
          onClick={touch}
          leading={<Icon icon={Clipboard} />}
          title="Clipboard history"
          end={<Keys keys={["Ctrl", "⇧", "V"]} />}
        />
      </Plain>
      <Plain>
        <Row
          leading={<Icon icon={Bell} />}
          title="A very long title that does not fit in the room it has, so it is cut"
          description="And a second line that is just as long as the title, to show how it is cut too"
          end={<Chip kind="accent">New</Chip>}
        />
      </Plain>
    </div>
  ),
};

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-4">
        <PlainRows />
        <InsetRows />
        <Backdrop className="rounded-lg p-3">
          <GlassRows />
        </Backdrop>
      </div>
    </StoryGrid>
  ),
};

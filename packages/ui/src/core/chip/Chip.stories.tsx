import { Bell, ClipboardText, ListChecks, Timer } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Cell } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Chip, ChipRow, ChoiceChip, PersonChip } from "./Chip";

const meta: Meta<typeof Chip> = { title: "Core/Chip", component: Chip };
export default meta;
type Story = StoryObj<typeof Chip>;

const cells = "flex flex-wrap items-end gap-4";

const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

function OnGlass({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-lg p-6">
      <Glass className="p-6">{children}</Glass>
    </Backdrop>
  );
}

function OnPlain({
  compact,
  children,
}: {
  compact?: boolean;
  children: ReactNode;
}) {
  return (
    <Backdrop className={compact ? "compact rounded-lg p-6" : "rounded-lg p-6"}>
      <Surface className="p-6">{children}</Surface>
    </Backdrop>
  );
}

function Kinds() {
  return (
    <div className={cells}>
      <Cell caption="Label">
        <Chip>Kitchen tablet</Chip>
      </Cell>
      <Cell caption="Accent">
        <Chip kind="accent">This device</Chip>
      </Cell>
      <Cell caption="Status, success">
        <Chip kind="success" dot>
          Online
        </Chip>
      </Cell>
      <Cell caption="Status, warning">
        <Chip kind="warning" dot>
          Waiting to send
        </Chip>
      </Cell>
      <Cell caption="Status, neutral">
        <Chip dot>Offline</Chip>
      </Cell>
      <Cell caption="Status, danger">
        <Chip kind="danger" dot>
          Not reachable
        </Chip>
      </Cell>
      <Cell caption="Count">
        <Chip count={3}>Reminders</Chip>
      </Cell>
    </div>
  );
}

export const KindsOnGlass: Story = {
  name: "Kinds, on glass",
  render: () => (
    <OnGlass>
      <Kinds />
    </OnGlass>
  ),
};

export const KindsOnAPlainSurface: Story = {
  name: "Kinds, on a plain surface",
  render: () => (
    <OnPlain>
      <Kinds />
    </OnPlain>
  ),
};

function AreaRow() {
  return (
    <ChipRow className="max-w-[520px]">
      <ChoiceChip all chosen>
        All
      </ChoiceChip>
      <ChoiceChip icon={<Timer />}>Timers</ChoiceChip>
      <ChoiceChip icon={<ListChecks />}>Lists</ChoiceChip>
      <ChoiceChip icon={<ClipboardText />}>Clipboard</ChoiceChip>
      <ChoiceChip icon={<Bell />}>Alerts</ChoiceChip>
    </ChipRow>
  );
}

export const TheChipThatIsChosenOnGlass: Story = {
  name: "The chip that is chosen, on glass",
  parameters: pseudo,
  render: () => (
    <OnGlass>
      <div className="flex flex-col gap-4">
        <div className={cells}>
          <Cell caption="Rest">
            <ChoiceChip icon={<Bell />}>Alerts</ChoiceChip>
          </Cell>
          <Cell caption="Pointed at">
            <ChoiceChip icon={<Bell />} data-state="hover">
              Alerts
            </ChoiceChip>
          </Cell>
          <Cell caption="Pressed">
            <ChoiceChip icon={<Bell />} data-state="active">
              Alerts
            </ChoiceChip>
          </Cell>
          <Cell caption="On">
            <ChoiceChip icon={<Bell />} chosen>
              Alerts
            </ChoiceChip>
          </Cell>
          <Cell caption="Focus">
            <ChoiceChip icon={<Bell />} data-state="focus">
              Alerts
            </ChoiceChip>
          </Cell>
          <Cell caption="Disabled">
            <ChoiceChip icon={<Bell />} disabled>
              Alerts
            </ChoiceChip>
          </Cell>
        </div>
        <AreaRow />
      </div>
    </OnGlass>
  ),
};

export const TheChipThatIsChosenOnAPlainSurface: Story = {
  name: "The chip that is chosen, on a plain surface",
  parameters: pseudo,
  render: () => (
    <OnPlain compact>
      <div className="flex flex-col gap-4">
        <div className={cells}>
          <Cell caption="Rest">
            <ChoiceChip>Alerts</ChoiceChip>
          </Cell>
          <Cell caption="Pointed at">
            <ChoiceChip data-state="hover">Alerts</ChoiceChip>
          </Cell>
          <Cell caption="On">
            <ChoiceChip chosen>Alerts</ChoiceChip>
          </Cell>
          <Cell caption="Focus">
            <ChoiceChip data-state="focus">Alerts</ChoiceChip>
          </Cell>
          <Cell caption="Disabled">
            <ChoiceChip disabled>Alerts</ChoiceChip>
          </Cell>
        </div>
        <AreaRow />
      </div>
    </OnPlain>
  ),
};

function People() {
  return (
    <div className={cells}>
      <Cell caption="Initial">
        <PersonChip name="Alex" initial="A" className="accent-tide" />
      </Cell>
      <Cell caption="Photo">
        <PersonChip name="Sam" photo className="accent-ember" />
      </Cell>
      <Cell caption="Initial">
        <PersonChip name="Jo" initial="J" className="accent-aurora" />
      </Cell>
      <Cell caption="Touched">
        <PersonChip name="Kit" initial="K" touched className="accent-moss" />
      </Cell>
    </div>
  );
}

export const APersonOnGlass: Story = {
  name: "A person, on glass",
  render: () => (
    <OnGlass>
      <People />
    </OnGlass>
  ),
};

export const APersonOnAPlainSurface: Story = {
  name: "A person, on a plain surface",
  render: () => (
    <OnPlain compact>
      <People />
    </OnPlain>
  ),
};

export const InUse: Story = {
  render: () => (
    <Backdrop className="rounded-lg p-6">
      <Glass thick className="p-6">
        <div className="flex max-w-[520px] flex-col gap-3">
          <ChipRow>
            <ChoiceChip all chosen>
              All
            </ChoiceChip>
            <ChoiceChip icon={<Timer />}>Timers</ChoiceChip>
            <ChoiceChip icon={<ListChecks />}>Lists</ChoiceChip>
            <ChoiceChip icon={<Bell />}>Alerts</ChoiceChip>
          </ChipRow>
          <div className="flex items-center gap-3">
            <Chip kind="success" dot>
              Online
            </Chip>
            <Chip kind="accent">Office desktop</Chip>
            <PersonChip name="Sam" initial="S" className="accent-ember" />
          </div>
        </div>
      </Glass>
    </Backdrop>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Chip>Kitchen tablet</Chip>
          <Chip kind="accent">This device</Chip>
          <Chip kind="success" dot>
            Online
          </Chip>
          <Chip kind="warning" dot>
            Waiting
          </Chip>
          <Chip count={3}>Reminders</Chip>
        </div>
        <ChipRow>
          <ChoiceChip all chosen>
            All
          </ChoiceChip>
          <ChoiceChip icon={<Timer />}>Timers</ChoiceChip>
          <ChoiceChip icon={<Bell />}>Alerts</ChoiceChip>
        </ChipRow>
        <div className="flex flex-wrap items-center gap-2">
          <PersonChip name="Alex" initial="A" className="accent-tide" />
          <PersonChip name="Sam" photo className="accent-ember" />
        </div>
        <Glass className="flex flex-wrap items-center gap-2 p-3">
          <Chip kind="accent">This device</Chip>
          <Chip kind="success" dot>
            Online
          </Chip>
          <Chip kind="danger" dot>
            Not reachable
          </Chip>
        </Glass>
      </div>
    </StoryGrid>
  ),
};

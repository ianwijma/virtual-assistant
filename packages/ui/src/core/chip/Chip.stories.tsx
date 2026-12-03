import { Bell, ClipboardText, ListChecks, Timer } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Chip, ChipRow, ChoiceChip, PersonChip } from "./Chip";

const meta: Meta<typeof Chip> = { title: "Core/Chip", component: Chip };
export default meta;
type Story = StoryObj<typeof Chip>;

function Cell({ caption, children }: { caption: string; children: ReactNode }) {
  return (
    <figure className="m-0 flex flex-col items-center gap-2">
      {children}
      <figcaption className="type-caption text-text-2">{caption}</figcaption>
    </figure>
  );
}

const cells = "flex flex-wrap items-start gap-6";

function OnGlass({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-lg p-6">
      <Glass className="p-6">{children}</Glass>
    </Backdrop>
  );
}

function OnPlain({ children }: { children: ReactNode }) {
  return (
    <div className="compact">
      <Surface className="p-6">{children}</Surface>
    </div>
  );
}

function Kinds({ onGlass }: { onGlass?: boolean }) {
  return (
    <div className={cells}>
      <Cell caption="Label">
        <Chip onGlass={onGlass}>Kitchen tablet</Chip>
      </Cell>
      <Cell caption="Accent">
        <Chip kind="accent" onGlass={onGlass}>
          This device
        </Chip>
      </Cell>
      <Cell caption="Status, success">
        <Chip kind="success" dot onGlass={onGlass}>
          Online
        </Chip>
      </Cell>
      <Cell caption="Status, warning">
        <Chip kind="warning" dot onGlass={onGlass}>
          Waiting to send
        </Chip>
      </Cell>
      <Cell caption="Status, neutral">
        <Chip dot onGlass={onGlass}>
          Offline
        </Chip>
      </Cell>
      <Cell caption="Status, danger">
        <Chip kind="danger" dot onGlass={onGlass}>
          Not reachable
        </Chip>
      </Cell>
      <Cell caption="Count">
        <Chip count={3} onGlass={onGlass}>
          Reminders
        </Chip>
      </Cell>
    </div>
  );
}

export const KindsOnGlass: Story = {
  name: "Kinds, on glass",
  render: () => (
    <OnGlass>
      <Kinds onGlass />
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

function Chosen() {
  return (
    <div className="flex flex-col gap-6">
      <div className={cells}>
        <Cell caption="Rest">
          <ChoiceChip icon={<Bell />}>Alerts</ChoiceChip>
        </Cell>
        <Cell caption="On">
          <ChoiceChip icon={<Bell />} chosen>
            Alerts
          </ChoiceChip>
        </Cell>
        <Cell caption="Disabled">
          <ChoiceChip icon={<Bell />} disabled>
            Alerts
          </ChoiceChip>
        </Cell>
      </div>
      <p className="type-caption text-text-2">
        Point at a chip, press it or Tab to it to see the other states.
      </p>
      <ChipRow className="max-w-[520px]">
        <ChoiceChip all chosen>
          All
        </ChoiceChip>
        <ChoiceChip icon={<Timer />}>Timers</ChoiceChip>
        <ChoiceChip icon={<ListChecks />}>Lists</ChoiceChip>
        <ChoiceChip icon={<ClipboardText />}>Clipboard</ChoiceChip>
        <ChoiceChip icon={<Bell />}>Alerts</ChoiceChip>
      </ChipRow>
    </div>
  );
}

export const TheChipThatIsChosenOnGlass: Story = {
  name: "The chip that is chosen, on glass",
  render: () => (
    <OnGlass>
      <Chosen />
    </OnGlass>
  ),
};

export const TheChipThatIsChosenOnAPlainSurface: Story = {
  name: "The chip that is chosen, on a plain surface",
  render: () => (
    <OnPlain>
      <Chosen />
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
    <OnPlain>
      <People />
    </OnPlain>
  ),
};

export const InUse: Story = {
  render: () => (
    <Backdrop className="rounded-lg p-6">
      <Glass thick className="flex max-w-[560px] flex-col gap-4 p-6">
        <ChipRow>
          <ChoiceChip all chosen>
            All
          </ChoiceChip>
          <ChoiceChip icon={<Timer />}>Timers</ChoiceChip>
          <ChoiceChip icon={<ListChecks />}>Lists</ChoiceChip>
          <ChoiceChip icon={<Bell />}>Alerts</ChoiceChip>
        </ChipRow>
        <div className="flex items-center gap-3">
          <Chip kind="success" dot onGlass>
            Online
          </Chip>
          <Chip kind="accent" onGlass>
            Office desktop
          </Chip>
          <PersonChip name="Sam" initial="S" className="accent-ember" />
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
      </div>
    </StoryGrid>
  ),
};

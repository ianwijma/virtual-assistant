import {
  Bell,
  ClipboardText,
  Gear,
  ListChecks,
  Timer,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { Button } from "../button/Button";
import { Label } from "../label/Label";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Badged, Count, Dot } from "./Badge";

const meta: Meta<typeof Dot> = { title: "Core/Badge", component: Dot };
export default meta;
type Story = StoryObj<typeof Dot>;

function Cell({ caption, children }: { caption: string; children: ReactNode }) {
  return (
    <figure className="m-0 flex flex-col items-center gap-2">
      {children}
      <figcaption className="type-caption text-text-2">{caption}</figcaption>
    </figure>
  );
}

const cells = "flex flex-wrap items-end gap-6";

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

// A stand-in for the icon box, which is built elsewhere.
function IconBox({
  accent,
  children,
}: {
  accent?: boolean;
  children: ReactNode;
}) {
  return (
    <span
      className={`grid size-10 place-items-center rounded-md ${accent ? "bg-accent-soft text-accent" : "bg-control text-text"}`}
    >
      {children}
    </span>
  );
}

function Marks() {
  return (
    <div className={cells}>
      <Cell caption="Neutral">
        <Dot kind="neutral" />
      </Cell>
      <Cell caption="Accent">
        <Dot kind="accent" />
      </Cell>
      <Cell caption="Success">
        <Dot kind="success" />
      </Cell>
      <Cell caption="Warning">
        <Dot kind="warning" />
      </Cell>
      <Cell caption="Danger">
        <Dot kind="danger" />
      </Cell>
      <Cell caption="Count">
        <Count value={1} />
      </Cell>
      <Cell caption="Count">
        <Count value={9} />
      </Cell>
      <Cell caption="Count">
        <Count value={12} />
      </Cell>
      <Cell caption="Count">
        <Count value={100} />
      </Cell>
      <Cell caption="Neutral count">
        <Count value={2} neutral />
      </Cell>
    </div>
  );
}

export const DotsAndCountsOnGlass: Story = {
  name: "Dots and counts, on glass",
  render: () => (
    <OnGlass>
      <Marks />
    </OnGlass>
  ),
};

export const DotsAndCountsOnAPlainSurface: Story = {
  name: "Dots and counts, on a plain surface",
  render: () => (
    <OnPlain>
      <Marks />
    </OnPlain>
  ),
};

function Corners({ ground }: { ground: "glass" | "plain" }) {
  return (
    <div className={cells}>
      <Cell caption="Dot on an icon">
        <Badged ground={ground} badge={<Dot kind="accent" />}>
          <Bell />
        </Badged>
      </Cell>
      <Cell caption="Count on an icon">
        <Badged ground={ground} count badge={<Count value={3} />}>
          <Bell />
        </Badged>
      </Cell>
      <Cell caption="On an icon box">
        <Badged ground={ground} count badge={<Count value={1} />}>
          <IconBox>
            <Timer />
          </IconBox>
        </Badged>
      </Cell>
      <Cell caption="Accent box">
        <Badged ground={ground} count badge={<Count value={12} />}>
          <IconBox accent>
            <ListChecks />
          </IconBox>
        </Badged>
      </Cell>
      <Cell caption="99+">
        <Badged ground={ground} count badge={<Count value={120} />}>
          <IconBox>
            <ClipboardText />
          </IconBox>
        </Badged>
      </Cell>
      <Cell caption="Neutral number">
        <Badged ground={ground} count badge={<Count value={2} neutral />}>
          <IconBox>
            <Gear />
          </IconBox>
        </Badged>
      </Cell>
    </div>
  );
}

export const PlacedOnACornerOnGlass: Story = {
  name: "Placed on a corner, on glass",
  render: () => (
    <OnGlass>
      <Corners ground="glass" />
    </OnGlass>
  ),
};

export const PlacedOnACornerOnAPlainSurface: Story = {
  name: "Placed on a corner, on a plain surface",
  render: () => (
    <OnPlain>
      <Corners ground="plain" />
    </OnPlain>
  ),
};

function Counter() {
  const [value, setValue] = useState(3);
  return (
    <div className="flex items-center gap-6">
      <Badged ground="plain" count badge={<Count value={value} bump />}>
        <IconBox>
          <Bell />
        </IconBox>
      </Badged>
      <Button onClick={() => setValue((n) => n + 1)}>Add one</Button>
      <Button kind="quiet" onClick={() => setValue(9)}>
        Back to 9
      </Button>
    </div>
  );
}

export const ACountThatChanges: Story = {
  name: "A count that changes (pops, and grows to the right)",
  render: () => (
    <OnPlain>
      <Counter />
    </OnPlain>
  ),
};

export const AChangedSetting: Story = {
  name: "A changed setting",
  render: () => (
    <OnPlain>
      <div className="flex flex-col gap-3">
        <Label kind="field">
          Wake word <Dot kind="accent" />
        </Label>
        <Label kind="field">
          Volume of timers <Dot kind="accent" />
        </Label>
        <span className="flex items-center gap-3 type-label">
          <Dot kind="warning" />
          Office desktop has not been seen for two days
        </span>
      </div>
    </OnPlain>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center gap-3">
          <Dot kind="neutral" />
          <Dot kind="accent" />
          <Dot kind="success" />
          <Dot kind="warning" />
          <Dot kind="danger" />
          <Count value={12} />
          <Count value={100} />
          <Count value={2} neutral />
        </div>
        <div className="flex flex-wrap items-center gap-6">
          <Badged ground="plain" badge={<Dot kind="accent" />}>
            <Bell />
          </Badged>
          <Badged ground="plain" count badge={<Count value={12} />}>
            <IconBox accent>
              <ListChecks />
            </IconBox>
          </Badged>
        </div>
      </div>
    </StoryGrid>
  ),
};

import { LockSimple, PencilSimple } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Button } from "../button/Button";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Divider, EmptyLine, Label, NoteError, NoteOk, Path } from "./Label";

const meta: Meta<typeof Label> = { title: "Core/Label", component: Label };
export default meta;
type Story = StoryObj<typeof Label>;

const stack = "flex max-w-[420px] flex-col gap-3";

function OnGlass({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-lg p-6">
      <Glass thick className="p-6">
        {children}
      </Glass>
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

function Labels({ all }: { all?: boolean }) {
  return (
    <div className={stack}>
      <Label>Devices</Label>
      <Label icon={<LockSimple />}>For an admin</Label>
      {all ? <Label kind="day">Today</Label> : null}
      {all ? <Label kind="day">Yesterday</Label> : null}
      <Label kind="day">Monday 23 November</Label>
      {all ? (
        <Label kind="field" className="px-pad">
          Name of the device
        </Label>
      ) : null}
      <Path className="px-pad" parts={["Devices", "Kitchen tablet"]} />
    </div>
  );
}

export const LabelsAndThePathOnAPlainSurface: Story = {
  name: "Labels and the path, on a plain surface",
  render: () => (
    <OnPlain compact>
      <Labels all />
    </OnPlain>
  ),
};

export const LabelsAndThePathOnGlass: Story = {
  name: "Labels and the path, on glass",
  render: () => (
    <OnGlass>
      <Labels />
    </OnGlass>
  ),
};

function Notes({ onGlass }: { onGlass?: boolean }) {
  return (
    <div className={stack}>
      <Divider />
      {onGlass ? null : <Divider inset />}
      <Divider word="or" />
      <Divider
        tool={
          <Button kind="quiet" size="small" aria-label="Change">
            <PencilSimple />
          </Button>
        }
      />
      <EmptyLine>Nothing is waiting for you.</EmptyLine>
      <NoteOk>Saved on the Kitchen tablet</NoteOk>
      <NoteError>Jo changed this first. Your change was not saved.</NoteError>
    </div>
  );
}

export const DividersTheEmptyLineAndTheNotesOnAPlainSurface: Story = {
  name: "Dividers, the empty line and the notes, on a plain surface",
  render: () => (
    <OnPlain>
      <Notes />
    </OnPlain>
  ),
};

export const DividersTheEmptyLineAndTheNotesOnGlass: Story = {
  name: "Dividers, the empty line and the notes, on glass",
  render: () => (
    <OnGlass>
      <Notes onGlass />
    </OnGlass>
  ),
};

export const InUse: Story = {
  render: () => (
    <OnPlain compact>
      <div className="flex max-w-[420px] flex-col gap-1">
        <Path className="px-pad" parts={["Alerts", "Earlier"]} />
        <Label kind="day">Today</Label>
        <span className="type-body px-pad py-2">
          Sam added milk to the shopping list
        </span>
        <Divider inset />
        <span className="type-body px-pad py-2">The kitchen timer ended</span>
        <Label kind="day">Yesterday</Label>
        <EmptyLine>Nothing else is waiting for you.</EmptyLine>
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
      <div className="flex flex-col gap-2">
        <Label>Devices</Label>
        <Label icon={<LockSimple />}>For an admin</Label>
        <Label kind="day">Today</Label>
        <Path className="px-pad" parts={["Devices", "Kitchen tablet"]} />
        <Divider word="or" />
        <EmptyLine>Nothing is waiting for you.</EmptyLine>
        <NoteOk>Saved on the Kitchen tablet</NoteOk>
        <NoteError>Your change was not saved.</NoteError>
        <Glass className="p-3">
          <NoteError>On glass: your change was not saved.</NoteError>
        </Glass>
      </div>
    </StoryGrid>
  ),
};

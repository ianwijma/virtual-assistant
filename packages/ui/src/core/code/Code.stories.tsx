import type { Meta, StoryObj } from "@storybook/react-vite";
import { Button } from "../button/Button";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Code } from "./Code";

const meta: Meta<typeof Code> = { title: "Core/Code", component: Code };
export default meta;
type Story = StoryObj<typeof Code>;

const wrong = "That code is not right. Try again.";

function Cell({
  caption,
  children,
}: {
  caption: string;
  children: React.ReactNode;
}) {
  return (
    <figure className="flex flex-col gap-1">
      {children}
      <figcaption className="type-caption text-text-2">{caption}</figcaption>
    </figure>
  );
}

const focusFirst: Story["play"] = ({ canvasElement }) => {
  canvasElement.querySelector("input")?.focus();
};

export const States: Story = {
  render: () => (
    <Backdrop className="flex flex-col gap-3 rounded-lg p-4">
      <Cell caption="Partly typed: the next box has the focus">
        <Code defaultValue="481" />
      </Cell>
      <Cell caption="Complete">
        <Code defaultValue="481926" />
      </Cell>
      <Cell caption="Wrong">
        <Code defaultValue="481925" error message={wrong} />
      </Cell>
      <Cell caption="Waiting while it is checked">
        <Code defaultValue="481926" waiting />
      </Cell>
    </Backdrop>
  ),
  play: ({ canvasElement }) => {
    canvasElement.querySelector("input")?.focus();
  },
};

export const Empty: Story = {
  name: "Empty, the first box has the focus",
  render: () => <Code />,
  play: focusFirst,
};

export const OnAPlainSurface: Story = {
  name: "On a plain surface",
  render: () => (
    <Surface className="flex flex-col gap-3 p-4">
      <Cell caption="Partly typed">
        <Code defaultValue="481" />
      </Cell>
      <Cell caption="Wrong">
        <Code defaultValue="481925" error message={wrong} />
      </Cell>
    </Surface>
  ),
  play: focusFirst,
};

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <Cell caption="Roomy is the tablet, compact the desktop: use the toolbar">
      <Code defaultValue="481" />
    </Cell>
  ),
  play: focusFirst,
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Backdrop className="rounded-lg p-6">
      <Glass className="flex w-[380px] flex-col items-center gap-3 rounded-xl p-pad text-center">
        <span className="type-title">Sign in this device</span>
        <span className="type-body text-text-2">
          Type the code shown on the Kitchen tablet.
        </span>
        <Code defaultValue="48" />
        <Button kind="primary" size="large" disabled className="w-full">
          Continue
        </Button>
      </Glass>
    </Backdrop>
  ),
  play: focusFirst,
};

// Narrow place: the boxes shrink evenly to share the width.
export const NarrowPhone: Story = {
  name: "A narrow phone",
  render: () => (
    <div className="w-[260px]">
      <Code defaultValue="481" />
    </div>
  ),
  play: focusFirst,
};

export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-2">
        <Code defaultValue="481" />
        <Code defaultValue="481925" error message={wrong} />
        <Code defaultValue="481926" waiting />
      </div>
    </StoryGrid>
  ),
};

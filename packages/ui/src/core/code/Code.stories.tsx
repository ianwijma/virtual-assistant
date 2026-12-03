import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Button } from "../button/Button";
import { OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass } from "../surface/Surface";
import { Code } from "./Code";

const meta: Meta<typeof Code> = { title: "Core/Code", component: Code };
export default meta;
type Story = StoryObj<typeof Code>;

const wrong = "That code is not right. Try again.";

// Focus is a still: `data-state` sits on the input, and the row round it
// takes the focus inside it, which rings the box that waits.
const stills = {
  pseudo: { focusWithin: ['div:has(> input[data-state="focus"])'] },
};

function Cell({ caption, children }: { caption: string; children: ReactNode }) {
  return (
    <figure className="m-[0] flex flex-col items-start gap-[6px]">
      {children}
      <figcaption className="type-caption text-text-2">{caption}</figcaption>
    </figure>
  );
}

function Stack({ children }: { children: ReactNode }) {
  return <div className="flex flex-col gap-[10px]">{children}</div>;
}

export const States: Story = {
  parameters: stills,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Stack>
          <Cell caption="Empty, the first box has the focus">
            <Code data-state="focus" />
          </Cell>
          <Cell caption="Partly typed">
            <Code defaultValue="481" data-state="focus" />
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
        </Stack>
      </OnGlass>
      <OnPlain>
        <Stack>
          <Cell caption="On a plain surface, partly typed">
            <Code defaultValue="481" data-state="focus" />
          </Cell>
          <Cell caption="Wrong">
            <Code defaultValue="481925" error message={wrong} />
          </Cell>
        </Stack>
      </OnPlain>
    </div>
  ),
};

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  parameters: stills,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Cell caption="Roomy">
          <Code defaultValue="481" data-state="focus" />
        </Cell>
      </OnGlass>
      <div className="compact">
        <OnGlass>
          <Cell caption="Compact">
            <Code defaultValue="481" data-state="focus" />
          </Cell>
        </OnGlass>
      </div>
    </div>
  ),
};

export const InUse: Story = {
  name: "In use",
  parameters: stills,
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Glass className="flex w-[380px] flex-col items-center gap-4 rounded-xl p-pad text-center">
        <span className="type-title">Sign in this device</span>
        <span className="type-body text-text-2">
          Type the code shown on the Kitchen tablet.
        </span>
        <Code defaultValue="48" data-state="focus" />
        <Button kind="primary" size="large" disabled className="w-full">
          Continue
        </Button>
      </Glass>
    </Backdrop>
  ),
};

// Narrow place: the boxes shrink evenly to share the width.
export const NarrowPhone: Story = {
  name: "A narrow phone",
  parameters: stills,
  render: () => (
    <div className="w-[260px]">
      <Code defaultValue="481" data-state="focus" />
    </div>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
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

import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Cell, Cells, OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { BackLink, Link } from "./Link";

const meta: Meta<typeof Link> = { title: "Core/Link", component: Link };
export default meta;
type Story = StoryObj<typeof Link>;

// Pointed at, pressed and focus are stills from the pseudo-states addon.
const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

const stateCells = [
  ["rest", "Rest"],
  ["hover", "Pointed at"],
  ["active", "Pressed"],
  ["focus", "Focus"],
] as const;

function LinkStates() {
  return (
    <Cells>
      {stateCells.map(([state, caption]) => (
        <Cell key={state} caption={caption}>
          <Link data-state={state}>Try again</Link>
        </Cell>
      ))}
    </Cells>
  );
}

function Compact({ children }: { children: ReactNode }) {
  return <div className="compact">{children}</div>;
}

export const States: Story = {
  parameters: pseudo,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <LinkStates />
      </OnGlass>
      <Compact>
        <OnPlain>
          <LinkStates />
        </OnPlain>
      </Compact>
    </div>
  ),
};

export const TheBackLink: Story = {
  name: "The back link",
  parameters: pseudo,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Cells>
          {stateCells.map(([state, caption]) => (
            <Cell key={state} caption={caption}>
              <BackLink data-state={state}>Devices</BackLink>
            </Cell>
          ))}
        </Cells>
      </OnGlass>
      <Compact>
        <OnPlain>
          <Cells>
            <Cell caption="Compact">
              <BackLink>Devices</BackLink>
            </Cell>
          </Cells>
        </OnPlain>
      </Compact>
    </div>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <div className="flex flex-col gap-4">
      <Backdrop className="rounded-xl p-6">
        <Surface className="p-4">
          <div className="flex max-w-[460px] flex-col items-start gap-3">
            <BackLink>Devices</BackLink>
            <span className="type-title">Kitchen tablet</span>
            <span className="type-body text-text-2">
              Home cannot be reached. The last copy is from 09:14.{" "}
              <Link>Try again</Link>
            </span>
            <span className="type-label text-text-2">
              Your microphone is not set up. <Link>Set it up later</Link>
            </span>
          </div>
        </Surface>
      </Backdrop>
      <Backdrop className="rounded-xl p-6">
        <Glass thick className="p-4">
          <div className="flex max-w-[460px] flex-col items-start gap-3">
            <BackLink>Devices</BackLink>
            <span className="type-body text-text-2">
              Home cannot be reached. The last copy is from 09:14.{" "}
              <Link>Try again</Link>
            </span>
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
      <div className="flex flex-col items-start gap-3">
        <BackLink>Devices</BackLink>
        <span className="type-body text-text-2">
          Home cannot be reached. <Link>Try again</Link>
        </span>
      </div>
    </StoryGrid>
  ),
};

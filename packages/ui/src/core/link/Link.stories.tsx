import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { BackLink, Link } from "./Link";

const meta: Meta<typeof Link> = { title: "Core/Link", component: Link };
export default meta;
type Story = StoryObj<typeof Link>;

const row = "flex flex-wrap items-center gap-6";

function Plain({ children }: { children: ReactNode }) {
  return <Surface className="compact p-pad">{children}</Surface>;
}

export const States: Story = {
  render: () => (
    <div className="flex flex-col gap-6">
      <div className={row}>
        <Link>Try again</Link>
        <Link href="#away">Try again</Link>
      </div>
      <Plain>
        <div className={row}>
          <Link>Try again</Link>
        </div>
      </Plain>
    </div>
  ),
};

export const TheBackLink: Story = {
  name: "The back link",
  render: () => (
    <div className="flex flex-col gap-6">
      <BackLink>Devices</BackLink>
      <Plain>
        <BackLink>Devices</BackLink>
      </Plain>
    </div>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <div className="flex flex-col gap-6">
      <Surface className="flex max-w-[492px]flex-col items-start gap-3 p-pad">
        <BackLink>Devices</BackLink>
        <span className="type-title">Kitchen tablet</span>
        <span className="type-body text-text-2">
          Home cannot be reached. The last copy is from 09:14.{" "}
          <Link>Try again</Link>
        </span>
        <span className="type-label text-text-2">
          Your microphone is not set up. <Link>Set it up later</Link>
        </span>
      </Surface>
      <Backdrop className="rounded-lg p-6">
        <Glass className="flex max-w-[492px]flex-col items-start gap-3 p-pad">
          <BackLink>Devices</BackLink>
          <span className="type-body text-text-2">
            Home cannot be reached. The last copy is from 09:14.{" "}
            <Link>Try again</Link>
          </span>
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

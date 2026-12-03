import type { Meta, StoryObj } from "@storybook/react-vite";
import { Cell, Cells, FocusOnMount, OnBoth, OnGlass } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Setting } from "./Setting";
import { Toggle } from "./Toggle";

const meta: Meta<typeof Toggle> = { title: "Core/Toggle", component: Toggle };
export default meta;
type Story = StoryObj<typeof Toggle>;

// Pointed at and pressed are left to the pointer: hover and press the toggles.
export const States: Story = {
  render: () => (
    <OnGlass>
      <Cells>
        <Cell caption="Off">
          <Toggle aria-label="Off" />
        </Cell>
        <Cell caption="On">
          <Toggle aria-label="On" defaultChecked />
        </Cell>
        <Cell caption="Focus, off">
          <FocusOnMount>
            <Toggle aria-label="Focus, off" />
          </FocusOnMount>
        </Cell>
        <Cell caption="Disabled, off">
          <Toggle aria-label="Disabled, off" disabled />
        </Cell>
        <Cell caption="Disabled, on">
          <Toggle aria-label="Disabled, on" disabled defaultChecked />
        </Cell>
      </Cells>
    </OnGlass>
  ),
};

function Lines() {
  return (
    <div className="flex flex-col">
      <Setting
        title="Listen for the wake word"
        description={'Juno answers to "Hey Juno" on this tablet.'}
      >
        <Toggle aria-label="Listen for the wake word" defaultChecked />
      </Setting>
      <Setting
        title="Show timers on the idle screen"
        description="The Kitchen tablet shows them under the clock."
      >
        <Toggle aria-label="Show timers on the idle screen" />
      </Setting>
      <Setting
        title="Read notifications aloud"
        description="Changed, not saved yet."
        changed
      >
        <Toggle aria-label="Read notifications aloud" defaultChecked />
      </Setting>
      <Setting
        title="Listen in the dark"
        description="Needs the microphone to be allowed."
        disabled
      >
        <Toggle aria-label="Listen in the dark" disabled />
      </Setting>
    </div>
  );
}

export const InASettingLine: Story = {
  name: "In a setting line",
  render: () => (
    <OnBoth>
      <Lines />
    </OnBoth>
  ),
};

const accents = [
  "tide",
  "ember",
  "blossom",
  "cherry",
  "aurora",
  "moss",
  "graphite",
] as const;

export const InEveryAccent: Story = {
  name: "In every accent",
  render: () => (
    <OnGlass>
      <Cells>
        {accents.map((accent) => (
          <div key={accent} className={`accent-${accent}`}>
            <Cell caption={accent[0]?.toUpperCase() + accent.slice(1)}>
              <Toggle aria-label={accent} defaultChecked />
            </Cell>
          </div>
        ))}
      </Cells>
    </OnGlass>
  ),
};

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <div className="flex flex-col gap-4">
      {["", "compact"].map((density) => (
        <div key={density || "roomy"} className={density}>
          <OnGlass>
            <Cells>
              <Cell caption="Off">
                <Toggle aria-label="Off" />
              </Cell>
              <Cell caption="On">
                <Toggle aria-label="On" defaultChecked />
              </Cell>
              <Cell caption="Disabled, off">
                <Toggle aria-label="Disabled, off" disabled />
              </Cell>
              <Cell caption="Disabled, on">
                <Toggle aria-label="Disabled, on" disabled defaultChecked />
              </Cell>
            </Cells>
          </OnGlass>
        </div>
      ))}
    </div>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-3">
        <div className="flex items-center gap-4">
          <Toggle aria-label="Off" />
          <Toggle aria-label="On" defaultChecked />
          <Toggle aria-label="Disabled, off" disabled />
          <Toggle aria-label="Disabled, on" disabled defaultChecked />
        </div>
        <Lines />
      </div>
    </StoryGrid>
  ),
};

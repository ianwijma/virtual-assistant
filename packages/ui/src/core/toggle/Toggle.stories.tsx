import type { Meta, StoryObj } from "@storybook/react-vite";
import { Cell, Cells, OnBoth, OnGlass } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop } from "../surface/Surface";
import { Setting } from "./Setting";
import { Toggle } from "./Toggle";

const meta: Meta<typeof Toggle> = { title: "Core/Toggle", component: Toggle };
export default meta;
type Story = StoryObj<typeof Toggle>;

const stateCells = [
  ["Off", undefined, false],
  ["On", undefined, true],
  ["Pointed at, off", "hover", false],
  ["Pointed at, on", "hover", true],
  ["Pressed, off", "active", false],
  ["Pressed, on", "active", true],
  ["Focus, off", "focus", false],
  ["Focus, on", "focus", true],
  ["Disabled, off", "disabled", false],
  ["Disabled, on", "disabled", true],
] as const;

export const States: Story = {
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="active"]'],
      focusVisible: ['[data-state="focus"]'],
    },
  },
  render: () => (
    <OnGlass>
      <Cells>
        {stateCells.map(([caption, state, on]) => (
          <Cell key={caption} caption={caption}>
            <Toggle
              aria-label={caption}
              data-state={state}
              disabled={state === "disabled"}
              defaultChecked={on}
            />
          </Cell>
        ))}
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

const accentClasses: Record<(typeof accents)[number], string> = {
  tide: "accent-tide",
  ember: "accent-ember",
  blossom: "accent-blossom",
  cherry: "accent-cherry",
  aurora: "accent-aurora",
  moss: "accent-moss",
  graphite: "accent-graphite",
};

// On the backdrop, in light and then in dark, as on the page.
export const InEveryAccent: Story = {
  name: "In every accent",
  render: () => (
    <div className="flex flex-col gap-4">
      {["light", "dark"].map((scheme) => (
        <div key={scheme} className={`${scheme} text-text`}>
          <Backdrop className="rounded-xl p-6">
            <Cells>
              {accents.map((accent) => (
                <div key={accent} className={accentClasses[accent]}>
                  <Cell caption={accent[0]?.toUpperCase() + accent.slice(1)}>
                    <Toggle aria-label={accent} defaultChecked />
                  </Cell>
                </div>
              ))}
            </Cells>
          </Backdrop>
        </div>
      ))}
    </div>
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

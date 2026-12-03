import { Moon, SpeakerHigh, SpeakerSlash, Sun } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { Cell, Cells, OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Setting } from "../toggle/Setting";
import { Slider } from "./Slider";

const meta: Meta<typeof Slider> = { title: "Core/Slider", component: Slider };
export default meta;
type Story = StoryObj<typeof Slider>;

const volume = {
  lowIcon: <SpeakerSlash />,
  highIcon: <SpeakerHigh />,
};

function Volume({
  value,
  disabled,
  state,
}: {
  value: number;
  disabled?: boolean;
  state?: "hover" | "active" | "focus";
}) {
  return (
    <div className="w-[210px]">
      <Slider
        aria-label="Volume"
        defaultValue={value}
        disabled={disabled}
        data-state={state}
        {...volume}
      />
    </div>
  );
}

function StateCells() {
  return (
    <Cells>
      <Cell caption="Rest">
        <Volume value={60} />
      </Cell>
      <Cell caption="Pointed at">
        <Volume value={60} state="hover" />
      </Cell>
      <Cell caption="Dragged">
        <Volume value={60} state="active" />
      </Cell>
      <Cell caption="Focus on the bar">
        <Volume value={60} state="focus" />
      </Cell>
      <Cell caption="Disabled">
        <Volume value={60} disabled />
      </Cell>
      <Cell caption="Empty">
        <Volume value={0} />
      </Cell>
      <Cell caption="Full">
        <Volume value={100} />
      </Cell>
      <Cell caption="Nearly empty, 3%">
        <Volume value={3} />
      </Cell>
    </Cells>
  );
}

// The pointer states are stills. `data-state` sits on the input; the bar round
// it carries the hover and the press its track reacts to.
export const States: Story = {
  name: "States",
  parameters: {
    pseudo: {
      hover: ['div:has(> input[data-state="hover"])'],
      active: ['div:has(> input[data-state="active"])'],
      focusVisible: ['input[data-state="focus"]'],
    },
  },
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <StateCells />
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <StateCells />
        </OnPlain>
      </div>
    </div>
  ),
};

export const WithIconsAndAValue: Story = {
  name: "With icons and a value",
  render: () => (
    <OnGlass>
      <div className="flex w-[340px] flex-col gap-[10px]">
        <div className="flex flex-col gap-[10px]">
          <span className="type-label text-text-2">Volume</span>
          <Slider aria-label="Volume" defaultValue={40} {...volume} />
        </div>
        <div className="flex flex-col gap-[10px]">
          <span className="type-label text-text-2">Brightness</span>
          <Slider
            aria-label="Brightness"
            defaultValue={75}
            lowIcon={<Moon />}
            highIcon={<Sun />}
          />
        </div>
        <div className="flex flex-col gap-[10px]">
          <span className="type-label text-text-2">Wake word sensitivity</span>
          <Slider aria-label="Wake word sensitivity" defaultValue={60} />
          <div className="type-label flex justify-between text-text-2">
            <span>Fewer false wakes</span>
            <span>Hears more</span>
          </div>
        </div>
      </div>
    </OnGlass>
  ),
};

// In a setting line the slider takes its own width at the end.
const inLine = "flex-[0_1_220px]";

function Lines() {
  return (
    <div className="flex flex-col">
      <Setting title="Volume" description="The Kitchen tablet.">
        <Slider
          aria-label="Volume"
          className={inLine}
          defaultValue={40}
          {...volume}
        />
      </Setting>
      <Setting
        title="Brightness"
        description="Follows the room unless you move it."
        changed
      >
        <Slider
          aria-label="Brightness"
          className={inLine}
          defaultValue={75}
          lowIcon={<Moon />}
          highIcon={<Sun />}
        />
      </Setting>
      <Setting
        title="Wake word sensitivity"
        description={'Juno answers to "Hey Juno".'}
      >
        <Slider
          aria-label="Wake word sensitivity"
          className={inLine}
          defaultValue={60}
        />
      </Setting>
      <Setting title="Night volume" description="Set by Alex." disabled>
        <Slider
          aria-label="Night volume"
          className={inLine}
          defaultValue={20}
          disabled
        />
      </Setting>
    </div>
  );
}

export const InASettingLine: Story = {
  name: "In a setting line",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Lines />
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <Lines />
        </OnPlain>
      </div>
    </div>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-1">
        <Slider aria-label="Volume" defaultValue={60} {...volume} />
        <Slider aria-label="Empty" defaultValue={0} {...volume} />
        <Slider aria-label="Full" defaultValue={100} {...volume} />
        <Slider aria-label="Disabled" defaultValue={60} disabled {...volume} />
      </div>
    </StoryGrid>
  ),
};

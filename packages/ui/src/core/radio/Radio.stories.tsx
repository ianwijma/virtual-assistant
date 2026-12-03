import type { Meta, StoryObj } from "@storybook/react-vite";
import { Cell, Cells, OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Choice, ChoiceCard, Radio, RadioGroup } from "./Radio";

const meta: Meta<typeof Radio> = { title: "Core/Radio", component: Radio };
export default meta;
type Story = StoryObj<typeof Radio>;

// The rest props of a choice or a card go to its input, so `data-state` sits
// on the input. Pointed at and pressed are styles of the row, its parent label.
const pseudo = {
  pseudo: {
    hover: [
      'input[data-state="hover"]',
      'label:has(> input[data-state="hover"])',
    ],
    active: [
      'input[data-state="active"]',
      'label:has(> input[data-state="active"])',
    ],
    focusVisible: ['input[data-state="focus"]'],
  },
};

export const TheBareRadio: Story = {
  name: "The bare radio",
  parameters: pseudo,
  render: () => (
    <OnGlass>
      <Cells>
        <Cell caption="Off">
          <Radio aria-label="Off" />
        </Cell>
        <Cell caption="On">
          <Radio aria-label="On" defaultChecked />
        </Cell>
        <Cell caption="Pointed at">
          <Radio aria-label="Pointed at" data-state="hover" />
        </Cell>
        <Cell caption="On, pointed at">
          <Radio
            aria-label="On, pointed at"
            data-state="hover"
            defaultChecked
          />
        </Cell>
        <Cell caption="Pressed">
          <Radio aria-label="Pressed" data-state="active" />
        </Cell>
        <Cell caption="Focus">
          <Radio aria-label="Focus" data-state="focus" />
        </Cell>
        <Cell caption="Disabled">
          <Radio aria-label="Disabled" disabled />
        </Cell>
        <Cell caption="Disabled, on">
          <Radio aria-label="Disabled, on" disabled defaultChecked />
        </Cell>
      </Cells>
    </OnGlass>
  ),
};

function Providers() {
  return (
    <RadioGroup aria-label="How to hear" defaultValue="claude">
      <Choice
        value="local"
        title="A local model"
        description="On this server, private, slower"
      />
      <Choice
        value="claude"
        title="Claude Code"
        description="Cloud, needs your account"
      />
      <Choice
        value="openrouter"
        title="OpenRouter"
        description="Cloud, many models, needs a key"
      />
    </RadioGroup>
  );
}

export const TheChoice: Story = {
  name: "The choice",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Providers />
      </OnGlass>
      <OnPlain>
        <Providers />
      </OnPlain>
      <div className="compact">
        <OnGlass>
          <Providers />
        </OnGlass>
      </div>
    </div>
  ),
};

// One row in a group of its own, so that every state can be shown at once.
function Solo({
  description,
  chosen,
  disabled,
  state,
}: {
  description: string;
  chosen?: boolean;
  disabled?: boolean;
  state?: "hover" | "active" | "focus";
}) {
  return (
    <RadioGroup
      aria-label={description}
      slide={false}
      value={chosen ? "juno" : ""}
    >
      <Choice
        value="juno"
        title="Hey Juno"
        description={description}
        disabled={disabled}
        data-state={state}
      />
    </RadioGroup>
  );
}

export const StatesOfAChoice: Story = {
  name: "States of a choice",
  parameters: pseudo,
  render: () => (
    <OnGlass>
      <div className="flex max-w-[420px] flex-col gap-[6px]">
        <Solo description="Rest" />
        <Solo description="Pointed at" state="hover" />
        <Solo description="Pressed" state="active" />
        <Solo description="Focus" state="focus" />
        <Solo description="Disabled" disabled />
        <Solo description="Chosen" chosen />
        <Solo description="Chosen, pointed at" chosen state="hover" />
        <Solo description="Chosen, disabled" chosen disabled />
      </div>
    </OnGlass>
  ),
};

function Phone({ value = "personal" }: { value?: string }) {
  return (
    <RadioGroup
      aria-label="What the phone is for"
      defaultValue={value}
      slide={false}
      className="flex-row! items-start gap-3"
    >
      <div className="w-[240px]">
        <ChoiceCard
          value="personal"
          title="Personal"
          description="My phone. My notifications, clipboard and assistants."
        />
      </div>
      <div className="w-[240px]">
        <ChoiceCard
          value="shared"
          title="Shared"
          description="The family phone. Anyone can use it."
        />
      </div>
    </RadioGroup>
  );
}

function SoloCard({
  title,
  chosen,
  disabled,
  state,
}: {
  title: string;
  chosen?: boolean;
  disabled?: boolean;
  state?: "hover" | "active" | "focus";
}) {
  return (
    <RadioGroup
      aria-label={title}
      slide={false}
      value={chosen ? "x" : ""}
      className="w-[200px]"
    >
      <ChoiceCard
        value="x"
        title={title}
        description="What the phone is for."
        disabled={disabled}
        data-state={state}
      />
    </RadioGroup>
  );
}

export const TheCardForm: Story = {
  name: "The card form",
  parameters: pseudo,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Phone />
      </OnGlass>
      <OnGlass>
        <Cells>
          <Cell caption="Not chosen">
            <SoloCard title="Shared" />
          </Cell>
          <Cell caption="Chosen">
            <SoloCard title="Personal" chosen />
          </Cell>
          <Cell caption="Pointed at">
            <SoloCard title="Shared" state="hover" />
          </Cell>
          <Cell caption="Pressed">
            <SoloCard title="Shared" state="active" />
          </Cell>
          <Cell caption="Focus">
            <SoloCard title="Shared" state="focus" />
          </Cell>
          <Cell caption="Disabled">
            <SoloCard title="Shared" disabled />
          </Cell>
          <Cell caption="Chosen, disabled">
            <SoloCard title="Personal" chosen disabled />
          </Cell>
        </Cells>
      </OnGlass>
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
          <Radio aria-label="Off" />
          <Radio aria-label="On" defaultChecked />
          <Radio aria-label="Disabled" disabled />
        </div>
        <Providers />
        <Phone />
      </div>
    </StoryGrid>
  ),
};

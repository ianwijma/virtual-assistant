import type { Meta, StoryObj } from "@storybook/react-vite";
import { Cell, Cells, FocusOnMount, OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Choice, ChoiceCard, Radio, RadioGroup } from "./Radio";

const meta: Meta<typeof Radio> = { title: "Core/Radio", component: Radio };
export default meta;
type Story = StoryObj<typeof Radio>;

// Pointed at and pressed are left to the pointer: hover and press them.
export const TheBareRadio: Story = {
  name: "The bare radio",
  render: () => (
    <OnGlass>
      <Cells>
        <Cell caption="Off">
          <Radio aria-label="Off" />
        </Cell>
        <Cell caption="On">
          <Radio aria-label="On" defaultChecked />
        </Cell>
        <Cell caption="Focus">
          <FocusOnMount>
            <Radio aria-label="Focus" />
          </FocusOnMount>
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
}: {
  description: string;
  chosen?: boolean;
  disabled?: boolean;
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
      />
    </RadioGroup>
  );
}

export const StatesOfAChoice: Story = {
  name: "States of a choice",
  render: () => (
    <OnGlass>
      <div className="flex max-w-[420px] flex-col gap-[6px]">
        <Solo description="Rest" />
        <FocusOnMount>
          <Solo description="Focus" />
        </FocusOnMount>
        <Solo description="Disabled" disabled />
        <Solo description="Chosen" chosen />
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
}: {
  title: string;
  chosen?: boolean;
  disabled?: boolean;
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
      />
    </RadioGroup>
  );
}

export const TheCardForm: Story = {
  name: "The card form",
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
          <Cell caption="Focus">
            <FocusOnMount>
              <SoloCard title="Shared" />
            </FocusOnMount>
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

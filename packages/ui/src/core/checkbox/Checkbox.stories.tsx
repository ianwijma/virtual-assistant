import type { Meta, StoryObj } from "@storybook/react-vite";
import { Cell, Cells, OnBoth, OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Setting } from "../toggle/Setting";
import { Toggle } from "../toggle/Toggle";
import { Checkbox } from "./Checkbox";

const meta: Meta<typeof Checkbox> = {
  title: "Core/Checkbox",
  component: Checkbox,
};
export default meta;
type Story = StoryObj<typeof Checkbox>;

// The rest props go to the hidden input, so `data-state` sits on it. Pointed
// at and pressed are styles of the line, the input's parent label.
function Ticks() {
  return (
    <Cells>
      <Cell caption="Not done">
        <Checkbox>Milk</Checkbox>
      </Cell>
      <Cell caption="Done">
        <Checkbox defaultChecked>Bread</Checkbox>
      </Cell>
      <Cell caption="Pointed at">
        <Checkbox data-state="hover">Eggs</Checkbox>
      </Cell>
      <Cell caption="Pressed">
        <Checkbox data-state="active">Butter</Checkbox>
      </Cell>
      <Cell caption="Focus">
        <Checkbox data-state="focus">Olive oil</Checkbox>
      </Cell>
      <Cell caption="Disabled">
        <Checkbox disabled>Jam</Checkbox>
      </Cell>
      <Cell caption="Disabled, done">
        <Checkbox disabled defaultChecked>
          Honey
        </Checkbox>
      </Cell>
    </Cells>
  );
}

export const TheRoundTick: Story = {
  name: "The round tick",
  parameters: {
    pseudo: {
      hover: ['label:has(> [data-state="hover"])'],
      active: ['label:has(> [data-state="active"])'],
      focusVisible: ['[data-state="focus"]'],
    },
  },
  render: () => (
    <OnBoth>
      <Ticks />
    </OnBoth>
  ),
};

function Shopping() {
  return (
    <div className="flex flex-col gap-2">
      <span className="type-body-strong">Shopping</span>
      <div className="flex min-w-[240px] flex-col">
        <Checkbox defaultChecked>Bread</Checkbox>
        <Checkbox>Milk</Checkbox>
        <Checkbox>Eggs</Checkbox>
        <Checkbox defaultChecked>Washing-up liquid</Checkbox>
      </div>
    </div>
  );
}

export const InUseTheShoppingList: Story = {
  name: "In use: the shopping list",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Shopping />
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <Shopping />
        </OnPlain>
      </div>
    </div>
  ),
};

function TellMeAbout() {
  return (
    <div className="flex w-[380px] flex-col">
      <span className="type-label px-pad text-text-2">Tell me about</span>
      <Setting title="Timers" description="When one ends.">
        <Toggle aria-label="Timers" defaultChecked />
      </Setting>
      <Setting title="Messages" description="From Alex, Sam, Jo and Kit.">
        <Toggle aria-label="Messages" defaultChecked />
      </Setting>
      <Setting title="Lists" description="When something is added.">
        <Toggle aria-label="Lists" />
      </Setting>
    </div>
  );
}

// There is no square checkbox: several choices are a toggle each.
export const SeveralThingsInSettings: Story = {
  name: "Several things in settings",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <TellMeAbout />
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <TellMeAbout />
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
      <div className="flex flex-col">
        <Checkbox defaultChecked>Bread</Checkbox>
        <Checkbox>Milk</Checkbox>
        <Checkbox>Eggs</Checkbox>
        <Checkbox disabled>Jam</Checkbox>
        <Checkbox disabled defaultChecked>
          Honey
        </Checkbox>
      </div>
    </StoryGrid>
  ),
};

import {
  Chat,
  DeviceMobile,
  ListChecks,
  Moon,
  Sun,
  Timer,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import {
  Cell,
  Cells,
  FocusOnMount,
  OnBoth,
  OnGlass,
  OnPlain,
} from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Setting } from "../toggle/Setting";
import { Segmented, type SegmentOption } from "./Segmented";

const meta: Meta<typeof Segmented> = {
  title: "Core/Segmented control",
  // The id follows the page's file name.
  id: "core-segmented",
  component: Segmented,
};
export default meta;
type Story = StoryObj<typeof Segmented>;

const words = (...names: string[]): SegmentOption[] =>
  names.map((name) => ({ value: name, label: name }));

const sizes = words("Small", "Medium", "Large");
const appearance: SegmentOption[] = [
  { value: "Light", icon: <Sun />, title: "Light" },
  { value: "Dark", icon: <Moon />, title: "Dark" },
  {
    value: "Follows the device",
    icon: <DeviceMobile />,
    title: "Follows the device",
  },
];
const areas: SegmentOption[] = [
  { value: "Chat", label: "Chat", icon: <Chat /> },
  { value: "Timers", label: "Timers", icon: <Timer /> },
  { value: "Lists", label: "Lists", icon: <ListChecks /> },
];

function TwoThreeFour() {
  return (
    <Cells>
      <Cell caption="Two">
        <Segmented
          aria-label="Density"
          options={words("Roomy", "Compact")}
          defaultValue="Roomy"
        />
      </Cell>
      <Cell caption="Three">
        <Segmented aria-label="Size" options={sizes} defaultValue="Medium" />
      </Cell>
      <Cell caption="Four">
        <Segmented
          aria-label="Night mode"
          options={words("Always", "At night", "Never", "Ask")}
          defaultValue="Always"
        />
      </Cell>
    </Cells>
  );
}

export const TwoThreeAndFour: Story = {
  name: "Two, three and four",
  render: () => (
    <OnBoth>
      <TwoThreeFour />
    </OnBoth>
  ),
};

function IconCells() {
  return (
    <Cells>
      <Cell caption="Icon and word">
        <Segmented aria-label="Area" options={areas} defaultValue="Chat" />
      </Cell>
      <Cell caption="Icon alone: light, dark, device">
        <Segmented
          aria-label="Appearance"
          options={appearance}
          defaultValue="Light"
        />
      </Cell>
    </Cells>
  );
}

export const WithIcons: Story = {
  name: "With icons",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <IconCells />
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <IconCells />
        </OnPlain>
      </div>
    </div>
  ),
};

// Pointed at and pressed are left to the pointer: hover and press a segment.
export const States: Story = {
  render: () => (
    <OnGlass>
      <Cells>
        <Cell caption="Rest">
          <Segmented aria-label="Rest" options={sizes} defaultValue="Medium" />
        </Cell>
        <Cell caption="Focus">
          <FocusOnMount>
            <Segmented
              aria-label="Focus"
              options={sizes}
              defaultValue="Medium"
            />
          </FocusOnMount>
        </Cell>
        <Cell caption="One segment disabled">
          <Segmented
            aria-label="One segment disabled"
            options={sizes.map((option) =>
              option.value === "Large" ? { ...option, disabled: true } : option,
            )}
            defaultValue="Medium"
          />
        </Cell>
        <Cell caption="Whole group disabled">
          <Segmented
            aria-label="Whole group disabled"
            options={sizes}
            defaultValue="Medium"
            disabled
          />
        </Cell>
      </Cells>
    </OnGlass>
  ),
};

function BlockLines() {
  return (
    <div className="flex max-w-[360px] flex-col gap-[10px]">
      <span className="type-label text-text-2">Chat text size</span>
      <Segmented
        block
        aria-label="Chat text size"
        options={sizes}
        defaultValue="Medium"
      />
      <span className="type-label text-text-2">Appearance</span>
      <Segmented
        block
        aria-label="Appearance"
        options={appearance}
        defaultValue="Light"
      />
    </div>
  );
}

export const FullWidth: Story = {
  name: "Full width",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <BlockLines />
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <BlockLines />
        </OnPlain>
      </div>
    </div>
  ),
};

function Lines() {
  return (
    <div className="flex flex-col">
      <Setting
        title="Appearance"
        description="Light, dark or follows the device."
      >
        <Segmented
          aria-label="Appearance"
          options={appearance}
          defaultValue="Follows the device"
        />
      </Setting>
      <Setting
        title="Chat text size"
        description="Changed, not saved yet."
        changed
      >
        <Segmented
          aria-label="Chat text size"
          options={sizes}
          defaultValue="Large"
        />
      </Setting>
    </div>
  );
}

export const InASettingLine: Story = {
  name: "In a setting line",
  render: () => (
    <OnGlass>
      <Lines />
    </OnGlass>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col items-start gap-3">
        <Segmented aria-label="Size" options={sizes} defaultValue="Medium" />
        <Segmented aria-label="Area" options={areas} defaultValue="Chat" />
        <Segmented
          aria-label="Appearance"
          options={appearance}
          defaultValue="Dark"
        />
        <Segmented
          aria-label="Disabled"
          options={sizes}
          defaultValue="Medium"
          disabled
        />
      </div>
    </StoryGrid>
  ),
};

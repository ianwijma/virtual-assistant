import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { StoryGrid } from "../story/StoryGrid";
import { Cell, OnBackdrop } from "../story/stories";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Select, type SelectOption } from "./Select";

const meta: Meta<typeof Select> = { title: "Core/Select", component: Select };
export default meta;
type Story = StoryObj<typeof Select>;

const models: SelectOption[] = [
  { value: "small", label: "Local model (small)" },
  { value: "large", label: "Local model (large)" },
  { value: "server", label: "Home server" },
];
const languages: SelectOption[] = [
  "English (UK)",
  "English (US)",
  "Dutch",
  "German",
  "French",
  "Spanish",
  "Italian",
  "Polish",
].map((label) => ({ value: label, label }));
const four = languages.slice(0, 4);
const wakeWords: SelectOption[] = [
  { value: "hey", label: "Hey Juno" },
  { value: "okay", label: "Okay Juno" },
];

// A cell the width of the page's, with room under it for an open list.
function Slot({
  caption,
  height = 60,
  children,
}: {
  caption: string;
  height?: number;
  children: ReactNode;
}) {
  return (
    <Cell caption={caption}>
      <div className="w-[215px]" style={{ minHeight: height }}>
        {children}
      </div>
    </Cell>
  );
}

// The pointer states as stills: `data-state` lands on the field itself.
// "Dutch" is the third item of the open Language list.
const fieldStates = {
  pseudo: {
    hover: [
      '[data-state="hover"]',
      '[role="listbox"][aria-label="Language"] [role="option"]:nth-child(3)',
    ],
    focusVisible: ['[data-state="focus"]'],
  },
};

export const States: Story = {
  parameters: fieldStates,
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Glass className="flex flex-wrap items-start gap-4 p-4">
        <Slot caption="Rest">
          <Select label="Speech model" options={models} defaultValue="small" />
        </Slot>
        <Slot caption="Pointed at">
          <Select
            label="Speech model"
            options={models}
            defaultValue="small"
            data-state="hover"
          />
        </Slot>
        <Slot caption="Focus">
          <Select
            label="Speech model"
            options={models}
            defaultValue="small"
            data-state="focus"
          />
        </Slot>
        <Slot caption="Changed">
          <Select
            label="Speech model"
            options={models}
            defaultValue="large"
            changed
          />
        </Slot>
        <Slot caption="Disabled">
          <Select
            label="Speech model"
            options={models}
            defaultValue="small"
            disabled
          />
        </Slot>
        <Slot caption="Nothing chosen yet">
          <Select
            label="Speech model"
            options={models}
            placeholder="Choose a model"
          />
        </Slot>
      </Glass>
    </Backdrop>
  ),
};

// While open, the field shows the accent border without the focus ring; the
// ring is on the item in the list. The page draws the ring on the field, and is
// to be redrawn (decision of 3 December 2026).
const openRing = {
  pseudo: {
    ...fieldStates.pseudo,
    focusVisible: ['[role="listbox"] [role="option"][aria-selected="true"]'],
  },
};

export const Open: Story = {
  parameters: openRing,
  render: () => (
    <OnBackdrop align="top">
      <Slot caption="Open, the first one chosen" height={220}>
        <Select
          label="Speech model"
          options={models}
          defaultValue="small"
          defaultOpen
        />
      </Slot>
      <Slot caption="Open, pointing at Dutch" height={270}>
        <Select
          label="Language"
          options={four}
          defaultValue="English (UK)"
          defaultOpen
        />
      </Slot>
    </OnBackdrop>
  ),
};

export const ALongList: Story = {
  name: "A long list, and on a phone",
  parameters: {
    pseudo: {
      focusVisible: ['[role="listbox"] [role="option"][aria-selected="true"]'],
    },
  },
  render: () => (
    <OnBackdrop align="top">
      <Slot
        caption="Eight languages: the list scrolls inside the menu"
        height={340}
      >
        <Select
          label="Language"
          options={languages}
          defaultValue="English (UK)"
          defaultOpen
        />
      </Slot>
      <Slot caption="Scrolled to the end: no fade" height={340}>
        <Select
          label="Language"
          options={languages}
          defaultValue="Polish"
          defaultOpen
        />
      </Slot>
    </OnBackdrop>
  ),
};

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <div className="flex flex-col gap-6">
      <Backdrop className="rounded-xl p-6">
        <Surface className="p-4">
          <Cell caption="Roomy, with a hint">
            <div className="w-[215px]">
              <Select
                label="Language"
                options={languages}
                defaultValue="English (UK)"
                hint="Used for the speech of Juno."
              />
            </div>
          </Cell>
        </Surface>
      </Backdrop>
      <div className="compact">
        <Backdrop className="rounded-xl p-6">
          <Surface className="p-4">
            <div className="flex flex-wrap items-start gap-4">
              <Cell caption="Compact">
                <div className="w-[215px]">
                  <Select
                    label="Language"
                    options={languages}
                    defaultValue="English (UK)"
                    hint="Used for the speech of Juno."
                  />
                </div>
              </Cell>
              <Slot caption="Compact, open" height={150}>
                <Select
                  label="Wake word"
                  options={wakeWords}
                  defaultValue="hey"
                  defaultOpen
                />
              </Slot>
            </div>
          </Surface>
        </Backdrop>
      </div>
    </div>
  ),
};

function Working() {
  const [value, setValue] = useState("small");
  return (
    <Backdrop className="rounded-xl p-6">
      <Surface className="min-h-[220px] w-[300px] p-4">
        <Select
          label="Speech model"
          options={models}
          value={value}
          onValueChange={setValue}
          changed={value !== "small"}
          hint={`Chosen: ${value}`}
        />
      </Surface>
    </Backdrop>
  );
}

// The select as it is used: press it, move with the arrows, choose.
export const InUse: Story = {
  name: "In use",
  render: () => <Working />,
};

export const OpeningTheFallback: Story = {
  name: "How it opens",
  render: () => (
    <OnBackdrop align="top">
      <Slot caption="Unfolds out of the field" height={220}>
        <Select label="Speech model" options={models} defaultValue="small" />
      </Slot>
      <Slot caption="The fallback: grows from the edge" height={220}>
        <Select
          label="Speech model"
          options={models}
          defaultValue="small"
          opening="grow"
        />
      </Slot>
    </OnBackdrop>
  ),
};

export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex min-h-[340px] flex-col gap-3">
        <Select
          label="Speech model"
          options={models}
          defaultValue="small"
          changed
        />
        <Select
          label="Language"
          options={four}
          defaultValue="Dutch"
          defaultOpen
        />
      </div>
    </StoryGrid>
  ),
};

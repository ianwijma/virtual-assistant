import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { Cell, Cells, OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { ColourWell, Swatch, SwatchPairs, SwatchRow } from "./Swatch";

const meta: Meta<typeof Swatch> = { title: "Core/Swatch", component: Swatch };
export default meta;
type Story = StoryObj<typeof Swatch>;

const accents = [
  "tide",
  "ember",
  "blossom",
  "cherry",
  "aurora",
  "moss",
  "graphite",
] as const;
const name = (accent: string) => accent[0]?.toUpperCase() + accent.slice(1);

const own: [string, string] = ["#E0457B", "#F2A93B"];
const pairs: [string, string][] = [
  ["#0F7B8A", "#F2C14E"],
  ["#3B4CCA", "#F28BB3"],
  ["#2E7D5B", "#E9D8A6"],
  ["#8E3B9E", "#FF9E7A"],
  own,
  ["#1D6FB8", "#6FD3C0"],
  ["#B5472B", "#F4D35E"],
  ["#2B6E8F", "#C3E0E5"],
  ["#5F4B8B", "#E8A0BF"],
  ["#3D7A45", "#C5E384"],
  ["#C2410C", "#FDBA74"],
  ["#334155", "#94A3B8"],
];

function Accents({
  start = "tide",
  ground = "glass",
  withOwn = false,
}: {
  start?: string;
  ground?: "glass" | "plain";
  withOwn?: boolean;
}) {
  const [chosen, setChosen] = useState(start);
  return (
    <SwatchRow aria-label="Accent">
      {accents.map((accent) => (
        <Swatch
          key={accent}
          accent={accent}
          ground={ground}
          label={name(accent)}
          chosen={chosen === accent}
          onClick={() => setChosen(accent)}
        />
      ))}
      {withOwn ? (
        <Swatch
          colors={own}
          ground={ground}
          label="Your own"
          chosen={chosen === "own"}
          onClick={() => setChosen("own")}
        />
      ) : null}
    </SwatchRow>
  );
}

export const TheSwatch: Story = {
  name: "The swatch",
  render: () => (
    <OnGlass>
      <div className="flex flex-col gap-[10px]">
        <Accents />
        <span className="type-label text-text-2">
          The seven accents, Tide chosen
        </span>
      </div>
    </OnGlass>
  ),
};

/** A specimen centred over its name, as the page's states are. */
function Centred({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <figure className="m-[0] flex flex-col items-center gap-[6px]">
      {children}
      <figcaption className="type-label text-text-2">{caption}</figcaption>
    </figure>
  );
}

const stills = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

// The pointer states are stills, set with the pseudo-states addon.
export const States: Story = {
  parameters: stills,
  render: () => (
    <OnGlass>
      <Cells>
        <Centred caption="Rest">
          <Swatch accent="ember" aria-label="Ember" />
        </Centred>
        <Centred caption="Pointed at">
          <Swatch accent="ember" aria-label="Ember" data-state="hover" />
        </Centred>
        <Centred caption="Pressed">
          <Swatch accent="ember" aria-label="Ember" data-state="active" />
        </Centred>
        <Centred caption="Focus">
          <Swatch accent="ember" aria-label="Ember" data-state="focus" />
        </Centred>
        <Centred caption="Chosen">
          <Swatch accent="ember" aria-label="Ember" chosen />
        </Centred>
        <Centred caption="Chosen, in focus">
          <Swatch accent="ember" aria-label="Ember" chosen data-state="focus" />
        </Centred>
        <Centred caption="Disabled">
          <Swatch accent="ember" aria-label="Ember" disabled />
        </Centred>
      </Cells>
    </OnGlass>
  ),
};

function Sizes() {
  return (
    <Cells>
      <Cell caption="Regular">
        <Swatch accent="tide" aria-label="Tide" />
      </Cell>
      <Cell caption="Small">
        <Swatch accent="tide" size="small" aria-label="Tide" />
      </Cell>
      <Cell caption="Small, chosen">
        <Swatch accent="tide" size="small" aria-label="Tide" chosen />
      </Cell>
      <Cell caption="Dot with a word">
        <span className="flex items-center gap-[10px]">
          <Swatch accent="tide" size="dot" />
          <span className="type-label text-text-2">
            Follows the household (Tide)
          </span>
        </span>
      </Cell>
    </Cells>
  );
}

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Sizes />
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <Sizes />
        </OnPlain>
      </div>
    </div>
  ),
};

function OwnAndPairs({ ground }: { ground: "glass" | "plain" }) {
  const [chosen, setChosen] = useState(4);
  return (
    <div className="flex flex-col gap-[10px]">
      <SwatchRow aria-label="Accent">
        {accents.map((accent) => (
          <Swatch
            key={accent}
            accent={accent}
            ground={ground}
            label={name(accent)}
          />
        ))}
        <Swatch colors={own} ground={ground} label="Your own" chosen />
      </SwatchRow>
      <span className="type-label text-text-2">
        A row with an own colour chosen
      </span>
      <SwatchPairs aria-label="Pairs of colours">
        {pairs.map((colors, index) => (
          <Swatch
            key={colors.join()}
            size="pair"
            colors={colors}
            ground={ground}
            aria-label={`Pair ${index + 1}`}
            chosen={chosen === index}
            onClick={() => setChosen(index)}
          />
        ))}
        <Swatch size="pair" own ground={ground} aria-label="Your own pair" />
      </SwatchPairs>
      <span className="type-label text-text-2">
        A grid of pairs, with the own colour at the end
      </span>
    </div>
  );
}

export const OwnColourAndPairs: Story = {
  name: "Own colour and pairs",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <OwnAndPairs ground="glass" />
      </OnGlass>
      <OnPlain>
        <OwnAndPairs ground="plain" />
      </OnPlain>
    </div>
  ),
};

function Wells() {
  return (
    <div className="accent-aurora">
      <div className="flex flex-wrap items-start gap-x-4 gap-y-3">
        <Cell caption="Main">
          <div className="w-[170px]">
            <ColourWell aria-label="Main" value="#5B43E0" />
          </div>
        </Cell>
        <Cell caption="Second">
          <div className="w-[170px]">
            <ColourWell aria-label="Second" value="#22C1E6" />
          </div>
        </Cell>
        <Cell caption="Pointed at">
          <div className="w-[170px]">
            <ColourWell
              aria-label="Main, pointed at"
              value="#5B43E0"
              data-state="hover"
            />
          </div>
        </Cell>
        <Cell caption="Focus">
          <div className="w-[170px]">
            <ColourWell
              aria-label="Main, in focus"
              value="#5B43E0"
              data-state="focus"
            />
          </div>
        </Cell>
        <Cell caption="Not a colour">
          <div className="w-[170px]">
            <ColourWell aria-label="Main, not a colour" value="#5B4" error />
          </div>
        </Cell>
        <Cell caption="Disabled">
          <div className="w-[170px]">
            <ColourWell aria-label="Main, disabled" value="#5B43E0" disabled />
          </div>
        </Cell>
      </div>
    </div>
  );
}

export const TheColourWell: Story = {
  name: "The colour well",
  parameters: stills,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Wells />
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <Wells />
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
      <div className="flex flex-col gap-2">
        <Accents start="ember" withOwn />
        <div className="w-[170px]">
          <ColourWell aria-label="Main" value="#5B43E0" />
        </div>
      </div>
    </StoryGrid>
  ),
};

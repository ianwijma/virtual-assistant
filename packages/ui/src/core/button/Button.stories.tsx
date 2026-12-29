import {
  CaretDown,
  Copy,
  PencilSimple,
  Plus,
  Trash,
  X,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { Cell, Cells, OnBoth, OnGlass } from "../story/stories";
import { Backdrop, Glass } from "../surface/Surface";
import { StoryGrid, StoryRow } from "../story/StoryGrid";
import { Button, type ButtonKind } from "./Button";

const meta: Meta<typeof Button> = { title: "Core/Button", component: Button };
export default meta;
type Story = StoryObj<typeof Button>;

const kindWords: [ButtonKind, string, string][] = [
  ["primary", "Save", "Primary"],
  ["default", "Snooze", "Default"],
  ["quiet", "Cancel", "Quiet"],
  ["warning", "Upgrade anyway", "Warning"],
  ["danger", "Remove", "Danger"],
];

export const Kinds: Story = {
  render: () => (
    <OnBoth>
      <Cells>
        {kindWords.map(([kind, word, caption]) => (
          <Cell key={kind} caption={caption}>
            <Button kind={kind}>{word}</Button>
          </Cell>
        ))}
      </Cells>
    </OnBoth>
  ),
};

// Pointed at, pressed and focus are shown as stills by the pseudo-states
// addon: the buttons carry a data attribute and the parameters name it.
// No prop on the Button itself.
const stateCells = [
  ["rest", "Rest"],
  ["hover", "Pointed at"],
  ["active", "Pressed"],
  ["focus", "Focus"],
  ["disabled", "Disabled"],
  ["waiting", "Waiting"],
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
      <div className="flex flex-col gap-4">
        {kindWords.map(([kind, word]) => (
          <Cells key={kind}>
            {stateCells.map(([state, caption]) =>
              // Quiet and danger buttons have no waiting still on the page.
              state === "waiting" &&
              (kind === "quiet" || kind === "danger") ? null : (
                <Cell key={state} caption={caption}>
                  <Button
                    kind={kind}
                    data-state={state}
                    disabled={state === "disabled"}
                    waiting={state === "waiting"}
                  >
                    {word}
                  </Button>
                </Cell>
              ),
            )}
          </Cells>
        ))}
      </div>
    </OnGlass>
  ),
};

function SizeCells() {
  return (
    <Cells>
      <Cell caption="Small">
        <Button size="small" kind="primary">
          Stop
        </Button>
      </Cell>
      <Cell caption="Regular">
        <Button kind="primary">Stop</Button>
      </Cell>
      <Cell caption="Large">
        <Button size="large" kind="primary">
          Continue
        </Button>
      </Cell>
      <Cell caption="Small">
        <Button size="small">Snooze</Button>
      </Cell>
      <Cell caption="Regular">
        <Button>Snooze</Button>
      </Cell>
      <Cell caption="Large">
        <Button size="large">Not now</Button>
      </Cell>
    </Cells>
  );
}

export const Sizes: Story = {
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <SizeCells />
      </OnGlass>
      <div className="compact">
        <OnGlass>
          <SizeCells />
        </OnGlass>
      </div>
    </div>
  ),
};

export const WithAnIcon: Story = {
  name: "With an icon",
  render: () => (
    <OnGlass>
      <Cells>
        <Cell caption="Icon and word">
          <Button kind="primary" icon={<Plus />}>
            Add a device
          </Button>
        </Cell>
        <Cell caption="Icon and word">
          <Button icon={<Copy />}>Copy</Button>
        </Cell>
        <Cell caption="Opens a menu">
          <Button trailingIcon={<CaretDown />}>Move to</Button>
        </Cell>
        <Cell caption="Icon alone">
          <Button iconOnly aria-label="Edit" icon={<PencilSimple />} />
        </Cell>
        <Cell caption="Quiet, icon alone">
          <Button kind="quiet" iconOnly aria-label="Close" icon={<X />} />
        </Cell>
        <Cell caption="Small close">
          <Button
            kind="quiet"
            size="small"
            iconOnly
            aria-label="Close"
            icon={<X />}
          />
        </Cell>
        <Cell caption="Danger">
          <Button kind="danger" icon={<Trash />}>
            Remove
          </Button>
        </Cell>
      </Cells>
    </OnGlass>
  ),
};

const actions = "flex gap-2 [&>button]:min-w-[0] [&>button]:flex-1";
const under = "type-label text-text-2";

export const ButtonsTogether: Story = {
  name: "Buttons together",
  render: () => (
    <OnGlass>
      <div className="flex flex-col gap-6">
        <div className="flex max-w-[340px] flex-col gap-3">
          <div className={actions}>
            <Button kind="primary">Stop</Button>
            <Button>Snooze 1 min</Button>
          </div>
          <span className={under}>Sharing the width, in a card</span>
          <div className={actions}>
            <Button size="large" kind="primary">
              Allow
            </Button>
            <Button size="large">Not now</Button>
          </div>
          <span className={under}>Large, in a sheet</span>
          <Button kind="primary" size="large" block>
            Continue
          </Button>
          <span className={under}>One button as wide as its place</span>
        </div>
        <div className="flex flex-col gap-3">
          <div className="flex justify-end gap-2">
            <Button kind="quiet">Discard</Button>
            <Button kind="primary">Save</Button>
          </div>
          <span className={under}>At the end of a bar</span>
        </div>
      </div>
    </OnGlass>
  ),
};

// The accent classes come from tokens.css, not from Tailwind.
const accents = [
  "tide",
  "ember",
  "blossom",
  "cherry",
  "aurora",
  "moss",
  "graphite",
];

function AccentRow({ scheme }: { scheme: "light" | "dark" }) {
  return (
    <Backdrop
      className={`${scheme} flex flex-wrap gap-4 rounded-xl p-6 text-text`}
    >
      {accents.map((accent) => (
        <Glass key={accent} className={`accent-${accent} p-pad`}>
          <Button kind="primary">
            {accent[0]?.toUpperCase()}
            {accent.slice(1)}
          </Button>
        </Glass>
      ))}
    </Backdrop>
  );
}

export const InEveryAccent: Story = {
  name: "In every accent",
  parameters: { ownScheme: true },
  render: () => (
    <div className="flex flex-col gap-4">
      <AccentRow scheme="light" />
      <AccentRow scheme="dark" />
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
        <StoryRow>
          <Button kind="primary">Save</Button>
          <Button>Snooze</Button>
          <Button kind="quiet">Cancel</Button>
          <Button kind="danger">Remove</Button>
          <Button kind="primary" icon={<Plus />}>
            Add
          </Button>
        </StoryRow>
        <StoryRow>
          <Button disabled>Off</Button>
          <Button kind="primary" waiting>
            Save
          </Button>
          <Button size="small">Small</Button>
          <Button size="large">Large</Button>
        </StoryRow>
      </div>
    </StoryGrid>
  ),
};

import {
  CaretDown,
  Copy,
  PencilSimple,
  Plus,
  Trash,
  X,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { StoryGrid, StoryRow } from "../story/StoryGrid";
import { Button, type ButtonKind } from "./Button";

const meta: Meta<typeof Button> = { title: "Core/Button", component: Button };
export default meta;
type Story = StoryObj<typeof Button>;

const row = "flex flex-wrap items-center gap-4";

const kindWords: [ButtonKind, string][] = [
  ["primary", "Save"],
  ["default", "Snooze"],
  ["quiet", "Cancel"],
  ["danger", "Remove"],
];

function KindRow() {
  return (
    <div className={row}>
      {kindWords.map(([kind, word]) => (
        <Button key={kind} kind={kind}>
          {word}
        </Button>
      ))}
    </div>
  );
}

// A plain surface or the glass of a card, as the page's demos show.
function OnGlass({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-lg p-6">
      <Glass className="p-pad">{children}</Glass>
    </Backdrop>
  );
}

export const Kinds: Story = {
  render: () => (
    <div className="flex flex-col gap-6">
      <KindRow />
      <Surface className="p-pad">
        <KindRow />
      </Surface>
      <OnGlass>
        <KindRow />
      </OnGlass>
    </div>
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
    <div className="flex flex-col gap-4">
      {kindWords.map(([kind, word]) => (
        <div key={kind} className={row}>
          {stateCells.map(([state, caption]) =>
            // Quiet and danger buttons have no waiting still on the page.
            state === "waiting" &&
            (kind === "quiet" || kind === "danger") ? null : (
              <figure
                key={state}
                className="m-0 flex flex-col items-center gap-2"
              >
                <Button
                  kind={kind}
                  data-state={state}
                  disabled={state === "disabled"}
                  waiting={state === "waiting"}
                >
                  {word}
                </Button>
                <figcaption className="type-label text-text-2">
                  {caption}
                </figcaption>
              </figure>
            ),
          )}
        </div>
      ))}
    </div>
  ),
};

function SizeRow() {
  return (
    <div className={row}>
      <Button size="small" kind="primary">
        Stop
      </Button>
      <Button kind="primary">Stop</Button>
      <Button size="large" kind="primary">
        Continue
      </Button>
      <Button size="small">Snooze</Button>
      <Button>Snooze</Button>
      <Button size="large">Not now</Button>
    </div>
  );
}

export const Sizes: Story = {
  render: () => (
    <div className="flex flex-col gap-6">
      <SizeRow />
      <div className="compact">
        <SizeRow />
      </div>
    </div>
  ),
};

export const WithAnIcon: Story = {
  name: "With an icon",
  render: () => (
    <div className={row}>
      <Button kind="primary" icon={<Plus />}>
        Add a device
      </Button>
      <Button icon={<Copy />}>Copy</Button>
      <Button trailingIcon={<CaretDown />}>Move to</Button>
      <Button iconOnly aria-label="Edit" icon={<PencilSimple />} />
      <Button kind="quiet" iconOnly aria-label="Close" icon={<X />} />
      <Button
        kind="quiet"
        size="small"
        iconOnly
        aria-label="Close"
        icon={<X />}
      />
      <Button kind="danger" icon={<Trash />}>
        Remove
      </Button>
    </div>
  ),
};

const actions = "flex gap-2 [&>button]:min-w-0 [&>button]:flex-1";

export const ButtonsTogether: Story = {
  name: "Buttons together",
  render: () => (
    <div className="flex flex-wrap gap-8">
      <div className="flex max-w-[340px] flex-1 flex-col gap-3">
        <div className={actions}>
          <Button kind="primary">Stop</Button>
          <Button>Snooze 1 min</Button>
        </div>
        <span className="type-label text-text-2">
          Sharing the width, in a card
        </span>
        <div className={actions}>
          <Button size="large" kind="primary">
            Allow
          </Button>
          <Button size="large">Not now</Button>
        </div>
        <span className="type-label text-text-2">Large, in a sheet</span>
        <Button kind="primary" size="large" block>
          Continue
        </Button>
        <span className="type-label text-text-2">
          One button as wide as its place
        </span>
      </div>
      <div className="flex flex-col gap-3">
        <div className="flex justify-end gap-2">
          <Button kind="quiet">Discard</Button>
          <Button kind="primary">Save</Button>
        </div>
        <span className="type-label text-text-2">At the end of a bar</span>
      </div>
    </div>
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
];

export const InEveryAccent: Story = {
  name: "In every accent",
  render: () => (
    <Backdrop className="flex flex-wrap gap-3 rounded-lg p-6">
      {accents.map((accent) => (
        <Glass key={accent} className={`accent-${accent} p-pad`}>
          <Button kind="primary">
            {accent[0]?.toUpperCase()}
            {accent.slice(1)}
          </Button>
        </Glass>
      ))}
    </Backdrop>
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

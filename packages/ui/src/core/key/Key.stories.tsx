import { ClipboardText, Timer } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Hint, Hints, Key, Keys } from "./Key";

const meta: Meta<typeof Key> = { title: "Core/Key", component: Key };
export default meta;
type Story = StoryObj<typeof Key>;

function Cell({ caption, children }: { caption: string; children: ReactNode }) {
  return (
    <figure className="m-0 flex flex-col items-center gap-2">
      {children}
      <figcaption className="type-caption text-text-2">{caption}</figcaption>
    </figure>
  );
}

const cells = "flex flex-wrap items-start gap-6";

function Footer() {
  return (
    <Hints>
      <Hint keys="↵">Open</Hint>
      <Hint keys={["Ctrl", "K"]}>More actions</Hint>
      <Hint keys="Esc" end>
        Close
      </Hint>
    </Hints>
  );
}

function All() {
  return (
    <div className="flex flex-col gap-4">
      <div className={cells}>
        <Cell caption="One key">
          <Key>Esc</Key>
        </Cell>
        <Cell caption="One key, a symbol">
          <Key>↵</Key>
        </Cell>
        <Cell caption="Chord">
          <Keys keys={["Ctrl", "⇧", "V"]} />
        </Cell>
        <Cell caption="Hint">
          <Hint keys="↵">Open</Hint>
        </Cell>
        <Cell caption="Hint with a chord">
          <Hint keys={["Ctrl", "K"]}>More actions</Hint>
        </Cell>
      </div>
      <Footer />
      <span className="type-caption text-text-2">A footer line of hints</span>
    </div>
  );
}

// The desktop is compact, so it is shown first.
export const KeyChordAndHintOnGlass: Story = {
  name: "Key, chord and hint, on glass",
  render: () => (
    <div className="compact">
      <Backdrop className="rounded-lg p-6">
        <Glass className="p-6">
          <All />
        </Glass>
      </Backdrop>
    </div>
  ),
};

export const KeyChordAndHintOnAPlainSurface: Story = {
  name: "Key, chord and hint, on a plain surface",
  render: () => (
    <div className="compact">
      <Surface className="p-6">
        <All />
      </Surface>
    </div>
  ),
};

export const Roomy: Story = {
  name: "Key, chord and hint, roomy",
  render: () => (
    <Surface className="p-6">
      <Footer />
    </Surface>
  ),
};

export const InUse: Story = {
  render: () => (
    <div className="compact">
      <Backdrop className="rounded-lg p-6">
        <Glass thick className="flex max-w-[520px] flex-col gap-2 p-6">
          <div className="flex items-center gap-3 type-label">
            <Timer />
            Kitchen timer, 4 min left
          </div>
          <div className="flex items-center gap-3 type-label">
            <ClipboardText />
            Clipboard: the wifi password
          </div>
          <hr className="m-0 h-px border-0 bg-line" />
          <Hints className="px-[0]!">
            <Hint keys="↵">Open</Hint>
            <Hint keys={["Ctrl", "K"]}>More actions</Hint>
            <Hint keys="Esc" end>
              Close
            </Hint>
          </Hints>
        </Glass>
      </Backdrop>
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
        <div className="flex flex-wrap items-center gap-3">
          <Key>Esc</Key>
          <Keys keys={["Ctrl", "⇧", "V"]} />
        </div>
        <Footer />
      </div>
    </StoryGrid>
  ),
};

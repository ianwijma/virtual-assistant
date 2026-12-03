import { ClipboardText, Timer } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Icon } from "../icon/Icon";
import { Cell, Cells, OnGlass, OnPlain } from "../story/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass } from "../surface/Surface";
import { Hint, Hints, Key, Keys } from "./Key";

const meta: Meta<typeof Key> = { title: "Core/Key", component: Key };
export default meta;
type Story = StoryObj<typeof Key>;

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

function Compact({ children }: { children: ReactNode }) {
  return <div className="compact">{children}</div>;
}

// The desktop is compact, so it is shown first: on glass, then on a plain
// surface, then roomy for a desktop set to roomy (light only, as the page).
export const KeyChordAndHint: Story = {
  name: "Key, chord and hint",
  render: () => (
    <div className="flex flex-col gap-4">
      <Compact>
        <OnGlass>
          <div className="flex flex-col gap-[10px]">
            <Cells>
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
            </Cells>
            <Footer />
            <span className="font-body [font-weight:500] text-[11px] leading-[14px] tracking-[0] text-text-2">
              A footer line of hints
            </span>
          </div>
        </OnGlass>
      </Compact>
      <Compact>
        <OnPlain>
          <div className="flex flex-col gap-[10px]">
            <Cells>
              <Cell caption="One key">
                <Key>Esc</Key>
              </Cell>
              <Cell caption="Chord">
                <Keys keys={["Ctrl", "⇧", "V"]} />
              </Cell>
              <Cell caption="Hint">
                <Hint keys="↵">Open</Hint>
              </Cell>
            </Cells>
            <Footer />
          </div>
        </OnPlain>
      </Compact>
      <div className="light text-text">
        <OnGlass>
          <Footer />
        </OnGlass>
      </div>
    </div>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Compact>
      <Backdrop className="rounded-xl p-6">
        <Glass thick className="p-4">
          <div className="flex max-w-[520px] flex-col gap-[10px]">
            <div className="flex items-center gap-[10px] type-label">
              <Icon icon={Timer} />
              Kitchen timer, 4 min left
            </div>
            <div className="flex items-center gap-[10px] type-label">
              <Icon icon={ClipboardText} />
              Clipboard: the wifi password
            </div>
            <hr className="m-[0] block h-[1px] border-0 bg-line" />
            <Hints className="px-[0px]!">
              <Hint keys="↵">Open</Hint>
              <Hint keys={["Ctrl", "K"]}>More actions</Hint>
              <Hint keys="Esc" end>
                Close
              </Hint>
            </Hints>
          </div>
        </Glass>
      </Backdrop>
    </Compact>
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

import type { Meta, StoryObj } from "@storybook/react-vite";
import { Character } from "../../../core/avatar/Avatar";
import { Bubble, Chat } from "../../../core/bubble/Bubble";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, Cells, OnBackdrop } from "../../../core/story/stories";
import { Backdrop } from "../../../core/surface/Surface";
import { ChatBar } from "../chat-bar/ChatBar";
import { inLightAndDark, LightAndDark } from "../LightAndDark";
import { FoldedCall, type FoldedCallProps } from "./FoldedCall";
import { FoldedCallCard } from "./FoldedCallCard";

const meta: Meta<typeof FoldedCall> = {
  title: "Composed/Folded call",
  component: FoldedCall,
  args: { name: "Juno", state: "listening", face: <Face /> },
};
export default meta;
type Story = StoryObj<typeof FoldedCall>;

// A stand-in for the animated face view (the figure package): 44 high.
function Face() {
  return <Character size={24} className="accent-aurora" />;
}

const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

function Fold(props: Partial<FoldedCallProps>) {
  return (
    <FoldedCall name="Juno" state="listening" face={<Face />} {...props} />
  );
}

// A stand-in for the screen: the fold on top, the chat under it, the chat bar at the foot.
function Screen(props: Partial<FoldedCallProps>) {
  return (
    <Backdrop className="relative h-[330px] w-[300px] flex-none overflow-hidden rounded-lg border border-solid border-line">
      <div className="absolute top-3 right-3 left-3 z-[4]">
        <Fold {...props} />
      </div>
      <div className="absolute top-[0] right-[0] bottom-[0] left-[0] flex flex-col justify-end px-4 pb-[calc(var(--control-h)+var(--s-1)*2+2px+var(--s-3)*2)]">
        <Chat>
          <Bubble side="me">How long is left on the pasta?</Bubble>
          <Bubble>Seven minutes.</Bubble>
        </Chat>
      </div>
      <div className="absolute right-3 bottom-3 left-3">
        <ChatBar />
      </div>
    </Backdrop>
  );
}

export const TheFoldedCall: Story = {
  name: "The folded call",
  render: () => (
    <div className="flex flex-col gap-4">
      <div className="light">
        <Cells align="top">
          <Cell caption="Speaking">
            <Screen state="speaking" />
          </Cell>
          <Cell caption="Listening">
            <Screen state="listening" />
          </Cell>
          <Cell caption="Muted">
            <Screen state="muted" />
          </Cell>
        </Cells>
      </div>
      <div className="dark rounded-xl bg-bg p-6 text-text">
        <Cells align="top">
          <Cell caption="Speaking">
            <Screen state="speaking" />
          </Cell>
          <Cell caption="Listening">
            <Screen state="listening" />
          </Cell>
          <Cell caption="Muted">
            <Screen state="muted" />
          </Cell>
        </Cells>
      </div>
    </div>
  ),
};

export const TheFoldsHeightAndSizes: Story = {
  name: "The fold's height and sizes",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <div className="flex flex-col gap-4">
      <OnBackdrop>
        <Cell caption="The fold on its own, roomy">
          <div className="w-[300px]">
            <Fold />
          </div>
        </Cell>
      </OnBackdrop>
      <div className="compact">
        <OnBackdrop>
          <Cell caption="Compact">
            <div className="w-[300px]">
              <Fold state="speaking" />
            </div>
          </Cell>
        </OnBackdrop>
      </div>
    </div>
  ),
};

export const InTheSideBar: Story = {
  name: "The card in the side bar",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <OnBackdrop>
      <Cells align="top">
        {(["speaking", "muted"] as const).map((state) => (
          <Cell key={state} caption={state === "muted" ? "Muted" : "Speaking"}>
            <div className="w-[224px]">
              <FoldedCallCard name="Juno" state={state} face={<Face />} />
            </div>
          </Cell>
        ))}
        <Cell caption="In the rail">
          <FoldedCallCard rail name="Juno" state="listening" face={<Face />} />
        </Cell>
      </Cells>
    </OnBackdrop>
  ),
};

export const PressedFocusNoBlur: Story = {
  name: "The fold: pressed, focus, no blur",
  parameters: { ...pseudo, ownScheme: true },
  render: () => (
    <div className="flex flex-col gap-4">
      <LightAndDark>
        <OnBackdrop>
          <Cells align="top">
            <Cell caption="Pointed at">
              <div className="w-[300px]">
                <Fold data-state="hover" />
              </div>
            </Cell>
            <Cell caption="Pressed">
              <div className="w-[300px]">
                <Fold data-state="active" className="scale-[0.99]" />
              </div>
            </Cell>
            <Cell caption="Focus">
              <div className="w-[300px]">
                <Fold data-state="focus" className="outline-accent!" />
              </div>
            </Cell>
          </Cells>
        </OnBackdrop>
      </LightAndDark>
      <div className="rounded-xl bg-bg p-6 text-text">
        <OnBackdrop>
          <Cell caption="No blur">
            <div className="w-[300px]">
              <Fold state="speaking" fallback="no-blur" />
            </div>
          </Cell>
        </OnBackdrop>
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
      <Backdrop className="rounded-lg p-3">
        <div className="flex w-[300px] flex-col gap-3">
          <Fold state="speaking" />
          <Fold state="muted" />
        </div>
      </Backdrop>
    </StoryGrid>
  ),
};

import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Character } from "../../../core/avatar/Avatar";
import { StoryGrid } from "../../../core/story/StoryGrid";
import {
  Cell,
  Cells,
  OnBackdrop,
  Wallpaper,
} from "../../../core/story/stories";
import { Backdrop, Glass } from "../../../core/surface/Surface";
import {
  CallHeader,
  type CallPerson,
  CallPersonChip,
  type CallState,
} from "./CallHeader";

const meta: Meta<typeof CallHeader> = {
  title: "Composed/Call header",
  component: CallHeader,
  args: { name: "Juno", state: "listening", time: "02:14" },
};
export default meta;
type Story = StoryObj<typeof CallHeader>;

const alexPhoto: CallPerson = {
  name: "Alex",
  photo: true,
  accent: "accent-ember",
};
const alex: CallPerson = { name: "Alex", initial: "A", accent: "accent-ember" };
const sam: CallPerson = { name: "Sam", initial: "S", accent: "accent-moss" };

const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

export const TheStateLine: Story = {
  name: "The state line",
  render: () => {
    const states: [CallState, string][] = [
      ["listening", "Listening"],
      ["speaking", "Speaking"],
      ["thinking", "Thinking"],
      ["asking", "Asking"],
      ["closing", "Closing…"],
      ["muted", "Muted"],
    ];
    return (
      <OnBackdrop>
        <Cells align="top">
          {states.map(([state, caption]) => (
            <Cell key={state} caption={caption}>
              <CallHeader
                name="Juno"
                state={state}
                time="02:14"
                person={alexPhoto}
              />
            </Cell>
          ))}
        </Cells>
      </OnBackdrop>
    );
  },
};

export const WhoItIsTalkingTo: Story = {
  name: "Who it is talking to",
  parameters: pseudo,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnBackdrop>
        <Cells align="top">
          <Cell caption="Recognised, with a photo">
            <CallHeader
              name="Juno"
              state="listening"
              time="02:14"
              person={alexPhoto}
            />
          </Cell>
          <Cell caption="Recognised, a letter">
            <CallHeader
              name="Juno"
              state="listening"
              time="02:14"
              person={alex}
            />
          </Cell>
          <Cell caption="Another person, another accent">
            <CallHeader
              name="Juno"
              state="listening"
              time="02:14"
              person={sam}
            />
          </Cell>
          <Cell caption="Nobody to name">
            <CallHeader name="Juno" state="listening" time="02:14" />
          </Cell>
          <Cell caption="Guest">
            <CallHeader name="Juno" state="listening" time="02:14" guest />
          </Cell>
        </Cells>
      </OnBackdrop>
      <OnBackdrop>
        <Cells align="top">
          <Cell caption="Rest">
            <CallPersonChip person={alexPhoto} className="accent-ember" />
          </Cell>
          <Cell caption="Pointed at">
            <CallPersonChip
              person={alexPhoto}
              className="accent-ember"
              data-state="hover"
            />
          </Cell>
          <Cell caption="Pressed">
            <CallPersonChip
              person={alexPhoto}
              className="accent-ember"
              data-state="active"
            />
          </Cell>
          <Cell caption="Focus">
            <CallPersonChip
              person={alexPhoto}
              className="accent-ember"
              data-state="focus"
            />
          </Cell>
          <Cell caption="Touched">
            <CallPersonChip
              person={alexPhoto}
              className="accent-ember"
              touched
            />
          </Cell>
          <Cell caption="Guest, focus">
            <CallPersonChip guest data-state="focus" />
          </Cell>
        </Cells>
      </OnBackdrop>
    </div>
  ),
};

export const TheMenuUnderTheChip: Story = {
  name: "The menu under the chip",
  render: () => (
    <OnBackdrop>
      <Cell caption="A report only">
        <div className="min-h-[200px] w-[300px]">
          <CallHeader
            name="Juno"
            state="listening"
            time="02:14"
            person={alexPhoto}
            menuOpen
          />
        </div>
      </Cell>
    </OnBackdrop>
  ),
};

// Stand-ins for the screen and the whole figure, on this page only.
function Screen({ wide, children }: { wide?: boolean; children: ReactNode }) {
  return (
    <Backdrop
      className={
        wide
          ? "relative h-[340px] w-full max-w-[760px] flex-none overflow-hidden rounded-lg border border-solid border-line"
          : "relative h-[400px] w-[300px] flex-none overflow-hidden rounded-lg border border-solid border-line"
      }
    >
      {children}
    </Backdrop>
  );
}

function NarrowScreen({ head }: { head: ReactNode }) {
  return (
    <Screen>
      <div className="absolute top-5 right-[0] left-[0] flex justify-center">
        {head}
      </div>
      <Character
        size={104}
        className="absolute right-[0] left-[0] mx-auto w-max"
        style={{ top: 128 }}
      />
    </Screen>
  );
}

function WideScreen({ head, said }: { head: ReactNode; said: string[] }) {
  return (
    <Screen wide>
      <div className="absolute top-5 left-5">{head}</div>
      <div className="absolute top-[0] bottom-[0] left-[0] w-[60%]">
        <Character
          size={120}
          className="absolute right-[0] left-[0] mx-auto w-max"
          style={{ top: 96 }}
        />
      </div>
      <Glass
        thick
        className="absolute top-3 right-3 bottom-3 flex w-[36%] flex-col justify-end gap-2 p-3 type-body"
      >
        <span className="self-end rounded-lg bg-accent px-3 py-2 text-on-accent">
          {said[0]}
        </span>
        <span className="self-start rounded-lg bg-control px-3 py-2">
          {said[1]}
        </span>
      </Glass>
    </Screen>
  );
}

export const NarrowAndWide: Story = {
  name: "Narrow, and wide",
  render: () => (
    <div className="flex flex-col gap-4">
      <div className="light">
        <Cells align="top">
          <Cell caption="Narrow: centred over the figure">
            <NarrowScreen
              head={
                <CallHeader
                  name="Juno"
                  state="listening"
                  time="02:14"
                  person={alexPhoto}
                />
              }
            />
          </Cell>
          <Cell caption="Wide: top left of the stage" width={760}>
            <WideScreen
              said={["How long is left on the pasta?", "Seven minutes."]}
              head={
                <CallHeader
                  wide
                  name="Juno"
                  state="listening"
                  time="02:14"
                  person={alexPhoto}
                />
              }
            />
          </Cell>
        </Cells>
      </div>
      <div className="dark rounded-xl bg-bg p-6 text-text">
        <Cells align="top">
          <Cell caption="Narrow, Sam speaking">
            <NarrowScreen
              head={<CallHeader name="Juno" state="speaking" person={sam} />}
            />
          </Cell>
          <Cell caption="Wide, a guest" width={760}>
            <WideScreen
              said={["What is on my list?", "Milk and eggs."]}
              head={<CallHeader wide name="Juno" state="speaking" guest />}
            />
          </Cell>
        </Cells>
      </div>
    </div>
  ),
};

function OnWallpaper({ children }: { children: ReactNode }) {
  return (
    <Wallpaper className="rounded-xl p-6 text-text">
      <Cells align="top">{children}</Cells>
    </Wallpaper>
  );
}

export const OverAPhoto: Story = {
  name: "Over a photo",
  render: () => (
    <div className="flex flex-col gap-4">
      <div className="light">
        <OnWallpaper>
          <Cell caption="On a small glass ground">
            <CallHeader
              onPhoto
              name="Juno"
              state="listening"
              time="02:14"
              person={alexPhoto}
            />
          </Cell>
          <Cell caption="Muted, a guest">
            <CallHeader onPhoto name="Juno" state="muted" guest />
          </Cell>
        </OnWallpaper>
      </div>
      <div className="dark">
        <OnWallpaper>
          <Cell caption="On a small glass ground">
            <CallHeader
              onPhoto
              name="Juno"
              state="listening"
              time="02:14"
              person={alexPhoto}
            />
          </Cell>
        </OnWallpaper>
      </div>
    </div>
  ),
};

export const ReadAcrossARoomAndCompact: Story = {
  name: "Read across a room, and compact",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnBackdrop>
        <Cells align="top">
          <Cell caption="Across a room (tablet)">
            <CallHeader
              far
              name="Juno"
              state="listening"
              time="02:14"
              person={alexPhoto}
            />
          </Cell>
          <Cell caption="Across a room, Sam asking">
            <CallHeader far name="Juno" state="asking" person={sam} />
          </Cell>
        </Cells>
      </OnBackdrop>
      <div className="compact">
        <OnBackdrop>
          <Cells align="top">
            <Cell caption="Compact">
              <CallHeader
                name="Juno"
                state="listening"
                time="02:14"
                person={alexPhoto}
              />
            </Cell>
            <Cell caption="Compact, Guest, muted">
              <CallHeader name="Juno" state="muted" guest />
            </Cell>
          </Cells>
        </OnBackdrop>
      </div>
    </div>
  ),
};

export const WhereBlurIsNotPossible: Story = {
  name: "Where blur is not possible",
  render: () => (
    <div className="light">
      <OnWallpaper>
        <Cell caption="No blur, over a photo">
          <CallHeader
            onPhoto
            fallback="no-blur"
            name="Juno"
            state="listening"
            time="02:14"
            person={alexPhoto}
          />
        </Cell>
      </OnWallpaper>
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
        <div className="flex flex-col items-start gap-4">
          <CallHeader
            name="Juno"
            state="listening"
            time="02:14"
            person={alexPhoto}
          />
          <CallHeader wide name="Juno" state="muted" guest />
        </div>
      </Backdrop>
    </StoryGrid>
  ),
};

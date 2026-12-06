import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Character } from "../../../core/avatar/Avatar";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, Cells } from "../../../core/story/stories";
import { Backdrop } from "../../../core/surface/Surface";
import type { ConversationEntry } from "../conversation/Conversation";
import { StandInLarge, StandInRow } from "../conversation/StandInCard";
import { inLightAndDark } from "../LightAndDark";
import { StageColumn } from "./StageColumn";

const meta: Meta<typeof StageColumn> = {
  title: "Composed/Stage column",
  component: StageColumn,
};
export default meta;
type Story = StoryObj<typeof StageColumn>;

const said: ConversationEntry[] = [
  {
    kind: "message",
    id: "1",
    side: "me",
    text: "Set a timer for pasta, 8 minutes",
  },
  {
    kind: "message",
    id: "2",
    side: "assistant",
    text: "Done. Eight minutes, ending at 18:40.",
  },
  { kind: "message", id: "3", side: "me", text: "Add milk to the list" },
  {
    kind: "message",
    id: "4",
    side: "assistant",
    text: "Milk is on the shopping list. It has 5 items now.",
  },
];

function Column({
  caption,
  width = 340,
  height = 420,
  entries = said,
  unreachable,
  children,
}: {
  caption: string;
  width?: number;
  height?: number;
  entries?: ConversationEntry[];
  unreachable?: boolean;
  children?: ReactNode;
}) {
  return (
    <Cell caption={caption}>
      <div style={{ width, height }} className="flex">
        <StageColumn
          conversation={{ entries }}
          unreachable={unreachable}
          className="h-full"
        >
          {children}
        </StageColumn>
      </div>
    </Cell>
  );
}

const rows = (
  <>
    <StandInRow plain kind="ask" />
    <StandInRow plain />
    <StandInRow plain kind="bell" />
  </>
);

const fullRows = (
  <>
    {rows}
    <StandInRow plain kind="list" />
    <StandInRow plain kind="mail" />
  </>
);

// The thread of the desktop window, where the last answer is shorter.
const saidShort: ConversationEntry[] = [
  ...said.slice(0, 3),
  {
    kind: "message",
    id: "4",
    side: "assistant",
    text: "Milk is on the shopping list.",
  },
];

export const EmptyAndTalking: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Empty, and talking",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Column caption="Empty" entries={[]} />
        <Column caption="Talking, one card">
          <StandInRow plain />
        </Column>
      </Cells>
    </Backdrop>
  ),
};

export const AnAnswerWithALargeCard: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "An answer with a large card",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Column
          caption="Large, for ten seconds"
          height={480}
          entries={said.slice(0, 2)}
        >
          <StandInLarge plain />
        </Column>
        <Column
          caption="After ten seconds, a row"
          height={480}
          entries={said.slice(0, 2)}
        >
          <StandInRow plain />
        </Column>
      </Cells>
    </Backdrop>
  ),
};

export const SeveralRowsAndScrolling: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Several rows, and scrolling when full",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Column caption="Three rows fit" height={480}>
          {rows}
        </Column>
        <Column caption="Full: the rows scroll" height={480}>
          {fullRows}
        </Column>
      </Cells>
    </Backdrop>
  ),
};

export const HomeCannotBeReached: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Home cannot be reached",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Column caption="Out of reach" height={480} unreachable>
        <StandInRow plain />
      </Column>
    </Backdrop>
  ),
};

/** A stage of the given size, the column docked at its right if shown. */
function Stage({
  width,
  height,
  zoom,
  figure = 150,
  showColumn = true,
  entries = said,
  children,
}: {
  entries?: ConversationEntry[];
  width: number;
  height: number;
  zoom?: number;
  /** The size of the stand-in figure, in pixels. */
  figure?: number;
  showColumn?: boolean;
  children?: ReactNode;
}) {
  return (
    <Backdrop
      className="relative overflow-hidden rounded-lg border border-solid border-line"
      style={{ width, height, zoom, maxWidth: "100%", flex: "none" }}
    >
      <div
        className="absolute flex items-center justify-center"
        style={{
          top: 0,
          bottom: 0,
          left: 0,
          right: showColumn ? "clamp(344px, calc(30% + 24px), 424px)" : 0,
        }}
      >
        <Character size={figure} />
      </div>
      {showColumn ? (
        <StageColumn conversation={{ entries }} docked>
          {children}
        </StageColumn>
      ) : null}
    </Backdrop>
  );
}

export const AGuestAndARecognisedPerson: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "A guest, and a recognised person",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cell caption="A recognised person or a guest: the same column">
        <Stage width={960} height={600} zoom={0.5}>
          <StandInRow plain ask />
          <StandInRow plain />
        </Stage>
      </Cell>
    </Backdrop>
  ),
};

export const OnTheTablet: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "On the tablet",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cell caption="A slice of the 1280 by 800 stage, shown at 80%: the column floats at the right, 12 from the edges, 384 wide">
        <Stage width={1280} height={800} zoom={0.8} figure={200}>
          <StandInRow plain ask />
          <StandInRow plain />
        </Stage>
      </Cell>
    </Backdrop>
  ),
};

export const InADesktopWindow: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "In a desktop or browser window",
  render: () => (
    <Backdrop className="compact rounded-xl p-6">
      <Cell caption="A window 960 by 600: the column is 320, its least, and the text is 12">
        <Stage width={960} height={600} figure={130} entries={saidShort}>
          <StandInRow plain ask />
          <StandInRow plain />
        </Stage>
      </Cell>
    </Backdrop>
  ),
};

export const HiddenByTheChatButton: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Hidden by the Chat button",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Cell caption="Shown at first">
          <Stage width={960} height={600} zoom={0.5}>
            <StandInRow plain />
          </Stage>
        </Cell>
        <Cell caption="Hidden: the whole stage for the figure">
          <Stage
            width={960}
            height={600}
            zoom={0.5}
            figure={260}
            showColumn={false}
          />
        </Cell>
      </Cells>
    </Backdrop>
  ),
};

export const AHeadingOnTheColumn: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "A heading on the column",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Column caption="No heading" entries={[]} />
    </Backdrop>
  ),
};

export const TheWidthOfTheColumn: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "The width of the column",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Column caption="960 wide: 320" width={320} height={380}>
          <StandInRow plain />
        </Column>
        <Column caption="1280 wide: 384" width={384} height={380}>
          <StandInRow plain />
        </Column>
        <Column caption="1920 wide: 400, the most" width={400} height={380}>
          <StandInRow plain />
        </Column>
      </Cells>
    </Backdrop>
  ),
};

export const TheTextSizeOnTheTablet: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "The text size on the tablet",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Column caption="Small" width={384} height={420}>
        <StandInRow plain />
      </Column>
    </Backdrop>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Column caption="In use" height={480}>
        {rows}
      </Column>
    </Backdrop>
  ),
};

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Backdrop className="rounded-lg p-3">
        <div className="flex h-[380px]">
          <StageColumn conversation={{ entries: said }} className="h-full">
            <StandInRow plain />
          </StageColumn>
        </div>
      </Backdrop>
    </StoryGrid>
  ),
};

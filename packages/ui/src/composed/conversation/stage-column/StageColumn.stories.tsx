import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, Cells } from "../../../core/story/stories";
import { Backdrop } from "../../../core/surface/Surface";
import type { ConversationEntry } from "../conversation/Conversation";
import { StandInLarge, StandInRow } from "../conversation/StandInCard";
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
    <StandInRow plain ask />
    <StandInRow plain />
    <StandInRow plain ask />
  </>
);

export const EmptyAndTalking: Story = {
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
      </Cells>
    </Backdrop>
  ),
};

export const SeveralRowsAndScrolling: Story = {
  name: "Several rows, and scrolling when full",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Column caption="Three rows fit" height={480}>
          {rows}
        </Column>
        <Column caption="Past 45%: the rows scroll" height={480}>
          {rows}
          <StandInRow plain />
          <StandInRow plain ask />
        </Column>
      </Cells>
    </Backdrop>
  ),
};

export const HomeCannotBeReached: Story = {
  name: "Home cannot be reached",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Column caption="Out of reach" height={480} unreachable>
        <StandInRow plain />
      </Column>
    </Backdrop>
  ),
};

export const OnTheTablet: Story = {
  name: "On the tablet",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cell caption="The stage is 1280 by 800: the column floats at the right, 12 from the edges, 384 wide">
        <div className="relative h-[800px] w-[1280px] overflow-hidden rounded-lg border border-solid border-line bg-bg">
          <div
            className="absolute inset-y-0 left-0 grid place-items-center text-text-2 type-caption"
            style={{ right: 408 }}
          >
            The figure stands here
          </div>
          <StageColumn conversation={{ entries: said }} docked>
            <StandInRow plain />
          </StageColumn>
        </div>
      </Cell>
    </Backdrop>
  ),
};

export const InADesktopWindow: Story = {
  name: "In a desktop or browser window",
  render: () => (
    <Backdrop className="compact rounded-xl p-6">
      <Cell caption="A window 960 by 600: the column is 320, its least, and the text is 12">
        <div className="relative h-[600px] w-[960px] overflow-hidden rounded-lg border border-solid border-line bg-bg">
          <StageColumn conversation={{ entries: said }} docked>
            <StandInRow plain />
          </StageColumn>
        </div>
      </Cell>
    </Backdrop>
  ),
};

export const TheWidthOfTheColumn: Story = {
  name: "The width of the column",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        {[
          { caption: "960 wide: 320", stage: 960 },
          { caption: "1280 wide: 384", stage: 1280 },
          { caption: "A larger screen: 400", stage: 1600 },
        ].map((one) => (
          <Cell key={one.caption} caption={one.caption}>
            <div
              className="relative h-[380px] overflow-hidden rounded-lg border border-solid border-line bg-bg"
              style={{ width: one.stage, zoom: 320 / 960 + 0.1 }}
            >
              <StageColumn conversation={{ entries: said }} docked>
                <StandInRow plain />
              </StageColumn>
            </div>
          </Cell>
        ))}
      </Cells>
    </Backdrop>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Column
        caption="A recognised person or a guest: the same column"
        height={480}
      >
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

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { Button } from "../button/Button";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface, Wallpaper } from "../surface/Surface";
import { Bubble, BubbleTime, Chat, LiveLine } from "./Bubble";

const meta: Meta<typeof Bubble> = { title: "Core/Bubble", component: Bubble };
export default meta;
type Story = StoryObj<typeof Bubble>;

// The page puts the caption above the specimen.
function Cell({
  caption,
  children,
}: {
  caption: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex min-w-[0] flex-col gap-1">
      <span className="type-caption text-text-2">{caption}</span>
      {children}
    </div>
  );
}

const columns = "flex flex-wrap items-start gap-6";
const column = "flex min-w-[240px] flex-1 flex-col gap-3";

function OnGlass({ children }: { children: React.ReactNode }) {
  return (
    <Backdrop className="rounded-xl p-6">
      <Glass className="p-4">{children}</Glass>
    </Backdrop>
  );
}

export const KindsOnGlass: Story = {
  name: "Kinds, on glass",
  render: () => (
    <OnGlass>
      <div className={columns}>
        <div className={column}>
          <Cell caption="Short, and one from each side">
            <Chat className="w-full">
              <Bubble>Your pasta timer has 7 minutes left.</Bubble>
              <Bubble side="me">Add milk to the list</Bubble>
            </Chat>
          </Cell>
          <Cell caption="Several in a row from one side">
            <Chat className="w-full">
              <Bubble side="me">Hello</Bubble>
              <Bubble side="me">Can you set a timer?</Bubble>
              <Bubble>For how long?</Bubble>
              <Bubble side="me">Eight minutes, for the pasta</Bubble>
              <Bubble side="me">Thanks</Bubble>
            </Chat>
          </Cell>
        </div>
        <div className={column}>
          <Cell caption="A conversation, with a long bubble (at most 80% of the width)">
            <Chat className="w-full">
              <Bubble>Good morning, Sam. Bin day is tomorrow.</Bubble>
              <Bubble side="me">Is the pasta timer still running?</Bubble>
              <Bubble>
                Yes. It has seven minutes left. I will tell you when it ends.
              </Bubble>
              <Bubble side="me">
                Thanks. Add milk and eggs to the shopping list.
              </Bubble>
              <Bubble>
                Done. The shopping list has 5 items now. Alex added rice
                earlier.
              </Bubble>
              <Bubble>
                Kit asked me to turn on the kitchen lights at six. I did that.
                Sam has since asked for them to be dimmed for dinner, so they
                are at 40 percent now. Tell me if you want them back at full
                strength.
              </Bubble>
            </Chat>
          </Cell>
        </div>
      </div>
    </OnGlass>
  ),
};

export const WhileItIsSaid: Story = {
  name: "While it is said, with a time, waiting and not sent, on a plain surface",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Surface className="p-4">
        <div className={columns}>
          <div className={column}>
            <Cell caption="With a time under each">
              <Chat className="w-full">
                <Bubble>Your pasta timer has 7 minutes left.</Bubble>
                <BubbleTime>14:32</BubbleTime>
                <Bubble side="me">Thanks, Juno</Bubble>
                <BubbleTime side="me">14:33</BubbleTime>
              </Chat>
            </Cell>
            <Cell caption="Waiting for the assistant">
              <Chat className="w-full">
                <Bubble side="me">Add milk and eggs to the list</Bubble>
                <Bubble waiting />
              </Chat>
            </Cell>
          </div>
          <div className={column}>
            <Cell caption="While the assistant is still speaking">
              <Chat className="w-full">
                <Bubble said="The pasta timer has seven">
                  minutes left, and the shopping list
                </Bubble>
              </Chat>
            </Cell>
            <Cell caption="Not sent">
              <Chat className="w-full">
                <Bubble side="me" error>
                  Remind Alex about the bin
                </Bubble>
                <BubbleTime side="me" error>
                  Not sent. Try again
                </BubbleTime>
              </Chat>
            </Cell>
          </div>
        </div>
      </Surface>
    </Backdrop>
  ),
};

export const ThreeTextSizes: Story = {
  name: "Three text sizes",
  render: () => (
    <OnGlass>
      <div className={columns}>
        {(["small", "medium", "large"] as const).map((size) => (
          <div key={size} className="min-w-[200px] flex-1">
            <Cell caption={size[0]?.toUpperCase() + size.slice(1)}>
              <Chat textSize={size} className="w-full">
                <Bubble>Your pasta timer has 7 minutes left.</Bubble>
                <Bubble side="me">Add milk to the list, please</Bubble>
              </Chat>
            </Cell>
          </div>
        ))}
      </div>
    </OnGlass>
  ),
};

export const TheLiveLineOfACall: Story = {
  name: "The live line of a call",
  render: () => (
    <div className="flex flex-col gap-6">
      <Backdrop className="flex flex-col gap-3 rounded-xl p-6">
        <LiveLine said="The pasta timer has seven">minutes left.</LiveLine>
        <LiveLine said="Bin day is tomorrow. I have put it on the list for">
          Sam and Jo.
        </LiveLine>
      </Backdrop>
      <Wallpaper className="rounded-xl p-6">
        <LiveLine said="The pasta timer has seven">minutes left.</LiveLine>
      </Wallpaper>
    </div>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Glass thick className="max-w-[420px] p-4">
        <Chat>
          <Bubble side="me">Add milk to the list</Bubble>
          <Bubble>Done. The shopping list has 5 items now.</Bubble>
          <BubbleTime>14:32</BubbleTime>
          <Bubble side="me">Set a timer for pasta</Bubble>
          <Bubble waiting />
        </Chat>
      </Glass>
    </Backdrop>
  ),
};

function Moving() {
  const [lines, setLines] = useState<
    { id: number; side: "assistant" | "me"; text: string }[]
  >([{ id: 0, side: "assistant", text: "Good morning, Alex." }]);
  const add = (side: "assistant" | "me") =>
    setLines((now) => [
      ...now,
      {
        id: now.length,
        side,
        text: side === "me" ? "Is the pasta on?" : "Yes.",
      },
    ]);
  return (
    <Surface className="max-w-[420px] p-4">
      <Chat>
        {lines.map((line) => (
          <Bubble key={line.id} side={line.side} arriving={line.id > 0}>
            {line.text}
          </Bubble>
        ))}
      </Chat>
      <div className="mt-4 flex gap-2">
        <Button size="small" onClick={() => add("me")}>
          Say something
        </Button>
        <Button size="small" onClick={() => add("assistant")}>
          Answer
        </Button>
      </div>
    </Surface>
  );
}

export const Motion: Story = { render: () => <Moving /> };

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Backdrop className="rounded-lg p-3">
        <Chat>
          <Bubble>Your pasta timer has 7 minutes left.</Bubble>
          <Bubble side="me">Add milk to the list</Bubble>
          <BubbleTime side="me">14:33</BubbleTime>
          <Bubble waiting />
          <Bubble side="me" error>
            Remind Alex about the bin
          </Bubble>
          <BubbleTime side="me" error>
            Not sent. Try again
          </BubbleTime>
        </Chat>
      </Backdrop>
    </StoryGrid>
  ),
};

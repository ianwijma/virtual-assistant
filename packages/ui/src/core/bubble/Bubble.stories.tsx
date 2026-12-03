import type { Meta, StoryObj } from "@storybook/react-vite";
import { useRef, useState } from "react";
import { Button } from "../button/Button";
import { StoryGrid } from "../story/StoryGrid";
import { CellAbove as Cell, OnGlass, Wallpaper } from "../story/stories";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Bubble, BubbleTime, Chat, LiveLine } from "./Bubble";

const meta: Meta<typeof Bubble> = { title: "Core/Bubble", component: Bubble };
export default meta;
type Story = StoryObj<typeof Bubble>;

const columns = "flex flex-wrap items-start gap-6";
const column = "flex min-w-[240px] flex-1 flex-col gap-3";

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

type Line = {
  id: number;
  side: "assistant" | "me";
  text: string;
  waiting?: boolean;
};

const opening: Line[] = [
  {
    id: 0,
    side: "assistant",
    text: "Good morning, Alex. Bin day is tomorrow.",
  },
];

function Moving() {
  const [lines, setLines] = useState<Line[]>(opening);
  const next = useRef(1);
  const timers = useRef<ReturnType<typeof setTimeout>[]>([]);
  const add = (line: Omit<Line, "id">) =>
    setLines((now) => [...now, { ...line, id: next.current++ }]);
  const after = (ms: number, run: () => void) => {
    timers.current.push(setTimeout(run, ms));
  };
  // The film's order: a bubble from me, the dots, then the answer.
  const replay = () => {
    for (const timer of timers.current) clearTimeout(timer);
    timers.current = [];
    setLines(opening);
    after(300, () =>
      add({ side: "me", text: "Is the pasta timer still running?" }),
    );
    after(1300, () => add({ side: "assistant", text: "", waiting: true }));
    after(3100, () =>
      setLines((now) =>
        now.map((line) =>
          line.waiting
            ? {
                ...line,
                waiting: false,
                text: "Seven minutes left. I will tell you when it is done.",
              }
            : line,
        ),
      ),
    );
  };
  return (
    <Surface className="max-w-[420px] p-4">
      <Chat className="h-[260px] justify-end overflow-hidden">
        {lines.map((line) => (
          <Bubble
            key={line.id}
            side={line.side}
            waiting={line.waiting}
            arriving={line.id > 0}
          >
            {line.text}
          </Bubble>
        ))}
      </Chat>
      <div className="mt-4 flex gap-2">
        <Button size="small" onClick={replay}>
          Replay
        </Button>
        <Button
          size="small"
          onClick={() => add({ side: "me", text: "Is the pasta on?" })}
        >
          Say something
        </Button>
        <Button
          size="small"
          onClick={() => add({ side: "assistant", text: "Yes." })}
        >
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

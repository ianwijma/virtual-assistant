import type { Meta, StoryObj } from "@storybook/react-vite";
import { Bubble, Chat } from "../../../core/bubble/Bubble";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, Cells } from "../../../core/story/stories";
import { Backdrop, Glass } from "../../../core/surface/Surface";
import { StandInTabBar } from "../conversation/StandInCard";
import { inLightAndDark } from "../LightAndDark";
import { ChatBar } from "./ChatBar";

const meta: Meta<typeof ChatBar> = {
  title: "Composed/Chat bar",
  component: ChatBar,
};
export default meta;
type Story = StoryObj<typeof ChatBar>;

// A bar without a handler cannot send, so the stories give it one.
const send = () => {};

const threeLines = "Milk, eggs and bread.\nAnd remind me at five.\nThanks!";
const tenLines = [
  "I need to pick up a few things on the way home.",
  "Milk, two litres, and the oat one for Sam.",
  "Eggs, a dozen, the big ones.",
  "Bread from the baker, not the shop.",
  "Tomatoes, about six.",
  "Basil, one pot.",
  "Pasta, the short kind.",
  "Parmesan, a small piece.",
  "And remind me at five to leave.",
  "Oh, and lemons.",
].join("\n");

// The page draws the field as focused (the accent ring) and as pressed (the
// send button pressed) with a class; the story does the same from outside.
const focused = "[&_div:has(>textarea)]:outline-accent";
const pressed =
  "[&_button]:scale-[.94] [&_button]:bg-[color-mix(in_srgb,var(--accent)_78%,var(--text))]";

/** The thread behind a bar: it keeps room at its foot for one line of the bar. */
function Thread({ tabs }: { tabs?: boolean }) {
  return (
    <div
      className={
        tabs
          ? "flex h-full flex-col justify-end pb-[calc(var(--control-h)+var(--s-2)+var(--s-1)*2+2px+var(--s-3)+74px)]"
          : "flex h-full flex-col justify-end pb-[calc(var(--control-h)+var(--s-2)+var(--s-1)*2+2px+var(--s-3))]"
      }
    >
      <Chat className="px-4 pt-4">
        <Bubble>Do you need anything else from the shop?</Bubble>
        <Bubble side="me">Add eggs and bread to the list.</Bubble>
        <Bubble>Done. Eggs and bread are on the list.</Bubble>
        <Bubble side="me">Thanks. Remind me at five.</Bubble>
        <Bubble>I will remind you at five.</Bubble>
      </Chat>
    </div>
  );
}

export const EmptyFocusTyping: Story = {
  name: "Empty, focus, typing",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Cell caption="Empty: send is off" width={300}>
          <ChatBar />
        </Cell>
        <Cell caption="Focus, nothing typed yet" width={300}>
          <div className={`w-full ${focused}`}>
            <ChatBar />
          </div>
        </Cell>
        <Cell caption="Typing: send is on" width={300}>
          <div className={`w-full ${focused}`}>
            <ChatBar onSend={send} defaultValue="Add milk to the list" />
          </div>
        </Cell>
        <Cell caption="Send pressed" width={300}>
          <div className={`w-full ${pressed}`}>
            <ChatBar onSend={send} defaultValue="Add milk to the list" />
          </div>
        </Cell>
      </Cells>
    </Backdrop>
  ),
};

export const ItGrowsWithTheWords: Story = {
  name: "It grows with the words",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        {[
          { caption: "Three lines", text: threeLines },
          {
            caption: "More than eight lines: it scrolls inside",
            text: tenLines,
          },
        ].map((one) => (
          <Cell key={one.caption} caption={one.caption} width={300}>
            <div
              className={`relative h-[400px] w-full overflow-hidden rounded-lg border border-solid border-line bg-bg ${focused}`}
            >
              <Thread />
              <div className="absolute right-3 bottom-3 left-3">
                <ChatBar onSend={send} defaultValue={one.text} />
              </div>
            </div>
          </Cell>
        ))}
      </Cells>
    </Backdrop>
  ),
};

export const WhenHomeCannotBeReached: Story = {
  name: "When home cannot be reached",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Cell caption="Out of reach: field and send are off" width={300}>
          <ChatBar unreachable />
        </Cell>
      </Cells>
    </Backdrop>
  ),
};

/** Not drawn on the page: a draft typed before the connection dropped stays inside. */
export const ADraftIsKept: Story = {
  name: "A draft is kept",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cell caption="A draft is kept inside, the words stay" width={300}>
        <ChatBar
          unreachable
          onSend={send}
          defaultValue="Add milk to the list"
        />
      </Cell>
    </Backdrop>
  ),
};

export const InAGlassColumn: Story = {
  name: "In a glass column",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        {[
          { caption: "In a column", text: "And bread", ring: focused },
          { caption: "Empty", text: "", ring: "" },
        ].map((one) => (
          <Cell key={one.caption} caption={one.caption}>
            <Glass
              thick
              className="flex h-[330px] w-[320px] flex-col justify-end gap-3 p-3"
            >
              <Chat className="mb-auto">
                <Bubble>What should I put on the list?</Bubble>
                <Bubble side="me">Milk and eggs.</Bubble>
                <Bubble>Milk and eggs are on the list.</Bubble>
              </Chat>
              <div className={`w-full ${one.ring}`}>
                <ChatBar inColumn onSend={send} defaultValue={one.text} />
              </div>
            </Glass>
          </Cell>
        ))}
      </Cells>
    </Backdrop>
  ),
};

export const AMicrophoneToStartACall: Story = {
  name: "A microphone to start a call",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Cell caption="Empty" width={300}>
          <ChatBar onCall={() => {}} />
        </Cell>
        <Cell caption="Typing" width={300}>
          <div className={`w-full ${focused}`}>
            <ChatBar
              onCall={() => {}}
              onSend={send}
              defaultValue="Add milk to the list"
            />
          </div>
        </Cell>
      </Cells>
    </Backdrop>
  ),
};

export const TheSendIcon: Story = {
  name: "The send icon",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Cell caption="Arrow with a stem" width={300}>
          <div className={`w-full ${focused}`}>
            <ChatBar onSend={send} defaultValue="Add milk" />
          </div>
        </Cell>
      </Cells>
    </Backdrop>
  ),
};

export const InTheDesktopLauncher: Story = {
  name: "In the desktop launcher",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="compact rounded-xl p-6">
      <Glass thick className="rounded-xl p-6">
        <div className="flex flex-col gap-4">
          <Cell caption="Compact, typing" width={300}>
            <div className={`w-full ${focused}`}>
              <ChatBar onSend={send} defaultValue="What is on my list?" />
            </div>
          </Cell>
          <Cell caption="Compact, empty" width={300}>
            <ChatBar />
          </Cell>
        </div>
      </Glass>
    </Backdrop>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells align="top">
        <Cell caption="No blur" width={300}>
          <div className={`w-full ${focused}`}>
            <ChatBar
              onSend={send}
              defaultValue="Add milk to the list"
              className="backdrop-filter-none! bg-glass-flat!"
            />
          </div>
        </Cell>
        <Cell caption="No blur, empty" width={300}>
          <ChatBar className="backdrop-filter-none! bg-glass-flat!" />
        </Cell>
      </Cells>
    </Backdrop>
  ),
};

export const InUse: Story = {
  name: "In use",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cell caption="One line, typing">
        <div
          className={`relative h-[520px] w-[320px] overflow-hidden rounded-lg border border-solid border-line bg-bg ${focused}`}
        >
          <Thread tabs />
          <StandInTabBar />
          <div className="absolute right-3 bottom-[calc(74px+var(--s-2))] left-3 z-[4]">
            <ChatBar onSend={send} defaultValue="Add lemons too" />
          </div>
        </div>
      </Cell>
    </Backdrop>
  ),
};

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Backdrop className="flex flex-col gap-3 rounded-lg p-3">
        <ChatBar onCall={() => {}} />
        <ChatBar onSend={send} defaultValue="Add milk to the list" />
        <ChatBar onSend={send} defaultValue={threeLines} />
        <ChatBar unreachable />
      </Backdrop>
    </StoryGrid>
  ),
};

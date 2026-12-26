import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { CellAbove as Cell } from "../../../core/story/stories";
import { Backdrop, Glass, Surface } from "../../../core/surface/Surface";
import { ChatBar } from "../chat-bar/ChatBar";
import { inLightAndDark } from "../LightAndDark";
import {
  Conversation,
  type ConversationEntry,
  type ConversationProps,
} from "./Conversation";
import { StandInLarge, StandInRow, StandInTabBar } from "./StandInCard";

const meta: Meta<typeof Conversation> = {
  title: "Composed/Conversation",
  component: Conversation,
};
export default meta;
type Story = StoryObj<typeof Conversation>;

const wrap = "flex flex-wrap items-start gap-4";

const timerAsk: ConversationEntry[] = [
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
];

const short: ConversationEntry[] = [
  ...timerAsk,
  { kind: "message", id: "3", side: "me", text: "Add milk to the list" },
  {
    kind: "message",
    id: "4",
    side: "assistant",
    text: "Milk is on the shopping list. It has 5 items now.",
  },
];

const sizeLines: ConversationEntry[] = [
  {
    kind: "message",
    id: "1",
    side: "assistant",
    text: "Your pasta timer has 7 minutes left.",
  },
  {
    kind: "message",
    id: "2",
    side: "me",
    text: "Add milk to the list, please",
  },
  {
    kind: "message",
    id: "3",
    side: "assistant",
    text: "Done. Milk is on the list.",
  },
];

/** A thread on a plain surface, with a caption above it. */
function OnPlain({
  caption,
  width = 380,
  ...props
}: { caption: string; width?: number } & ConversationProps) {
  return (
    <div style={{ width }}>
      <Cell caption={caption}>
        <Surface className="w-full p-3">
          <Conversation {...props} />
        </Surface>
      </Cell>
    </div>
  );
}

export const AShortThread: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "A short thread",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className={wrap}>
        <OnPlain caption="On a plain surface" entries={short} />
      </div>
    </Backdrop>
  ),
};

export const WithACardInLine: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "With a card in line",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className={wrap}>
        <OnPlain
          caption="The card as a row"
          entries={[
            ...timerAsk,
            { kind: "card", id: "c", card: <StandInRow /> },
            {
              kind: "message",
              id: "3",
              side: "me",
              text: "Add milk to the list",
            },
            {
              kind: "message",
              id: "4",
              side: "assistant",
              text: "Milk is on the list.",
            },
          ]}
        />
        <OnPlain
          caption="Large in place, for ten seconds"
          entries={[
            ...timerAsk,
            { kind: "card", id: "c", card: <StandInLarge />, large: true },
          ]}
        />
      </div>
    </Backdrop>
  ),
};

export const ListeningWaitingNotSentEmpty: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Listening, waiting, not sent, empty",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className={wrap}>
        <OnPlain
          caption="Listening"
          width={215}
          listening
          entries={[
            {
              kind: "message",
              id: "1",
              side: "me",
              text: "Is the pasta timer still running?",
            },
          ]}
        />
        <OnPlain
          caption="Waiting for the assistant"
          width={215}
          entries={[
            {
              kind: "message",
              id: "1",
              side: "me",
              text: "Is the pasta timer still running?",
            },
            {
              kind: "message",
              id: "2",
              side: "assistant",
              text: "",
              waiting: true,
            },
          ]}
        />
        <OnPlain
          caption="Not sent"
          width={215}
          entries={[
            {
              kind: "message",
              id: "1",
              side: "me",
              text: "Remind Alex about the bin",
              notSent: true,
            },
          ]}
        />
        <div style={{ width: 215 }}>
          <Cell caption="Empty">
            <Surface className="flex h-[200px] w-full">
              <Conversation entries={[]} className="flex-1" />
            </Surface>
          </Cell>
        </div>
      </div>
    </Backdrop>
  ),
};

export const ThreeTextSizes: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Three text sizes",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className={wrap}>
        {(["small", "medium", "large"] as const).map((size) => (
          <OnPlain
            key={size}
            caption={size[0]?.toUpperCase() + size.slice(1)}
            width={300}
            textSize={size}
            entries={sizeLines}
          />
        ))}
      </div>
    </Backdrop>
  ),
};

export const OnANarrowScreen: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "On a narrow screen",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className="relative h-[580px] w-[340px] overflow-hidden rounded-lg border border-solid border-line bg-bg">
        <div className="absolute top-[0] right-[0] bottom-[0] left-[0] flex flex-col justify-end px-4 pt-[calc(var(--s-3)+var(--s-12)+var(--s-3))] pb-[calc(var(--control-h)+var(--s-2)+var(--s-1)*2+2px+var(--s-3)+74px)]">
          <Conversation
            entries={[
              ...timerAsk,
              { kind: "card", id: "c", card: <StandInRow /> },
              {
                kind: "message",
                id: "3",
                side: "me",
                text: "Add milk to the list",
              },
              {
                kind: "message",
                id: "4",
                side: "assistant",
                text: "Milk is on the shopping list. It has 5 items now.",
              },
            ]}
          />
        </div>
        <Glass className="absolute top-3 right-3 left-3 z-[4] flex h-[var(--s-12)] items-center gap-3 rounded-full! px-4">
          <span className="type-heading flex-1">Juno</span>
          <Avatar size={32} className="accent-tide" photo name="Alex" />
        </Glass>
        <StandInTabBar />
        <div className="absolute right-3 bottom-[calc(74px+var(--s-2))] left-3 z-[4]">
          <ChatBar />
        </div>
      </div>
    </Backdrop>
  ),
};

export const Compact: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <div className="compact">
      <Backdrop className="rounded-xl p-6">
        <div className={wrap}>
          {(["small", "medium", "large"] as const).map((size) => (
            <OnPlain
              key={size}
              caption={size[0]?.toUpperCase() + size.slice(1)}
              width={300}
              textSize={size}
              entries={sizeLines}
            />
          ))}
        </div>
      </Backdrop>
    </div>
  ),
};

export const InsideTheGlassColumn: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Inside the glass column",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div style={{ width: 340 }}>
        <Cell caption="Small, in a glass column">
          <Glass thick className="w-full p-3">
            <Conversation textSize="small" entries={short} />
          </Glass>
        </Cell>
      </div>
    </Backdrop>
  ),
};

const plumber: ConversationEntry[] = [
  {
    kind: "message",
    id: "1",
    side: "me",
    text: "Remind me to call the plumber about the kitchen tap, and ask whether they can come on Thursday morning before ten, or else Friday afternoon, and say that the gate code has changed since the last visit.",
  },
  {
    kind: "message",
    id: "2",
    side: "assistant",
    text: "I will remind you at 09:00 tomorrow to call the plumber. I will also add a note: Thursday before ten, or Friday afternoon, and that the gate code has changed.",
  },
  { kind: "message", id: "3", side: "me", text: "Thanks" },
];

export const ALongMessage: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "A long message",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className={wrap}>
        <OnPlain caption="Medium" width={340} entries={plumber} />
        <div style={{ width: 340 }}>
          <Cell caption="Small, in a glass column">
            <Glass thick className="w-full p-3">
              <Conversation textSize="small" entries={plumber} />
            </Glass>
          </Cell>
        </div>
      </div>
    </Backdrop>
  ),
};

export const Days: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <OnPlain
        caption="The word on every day"
        width={360}
        entries={[
          { kind: "day", id: "d1", label: "Yesterday" },
          {
            kind: "message",
            id: "1",
            side: "me",
            text: "Is there bread left?",
          },
          {
            kind: "message",
            id: "2",
            side: "assistant",
            text: "You have one loaf, until Thursday.",
          },
          { kind: "day", id: "d2", label: "Today" },
          {
            kind: "message",
            id: "3",
            side: "me",
            text: "Set a timer for pasta, 8 minutes",
          },
          {
            kind: "message",
            id: "4",
            side: "assistant",
            text: "Done. Eight minutes, ending at 18:40.",
          },
        ]}
      />
    </Backdrop>
  ),
};

export const AdvancedMode: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Advanced mode: what was composed",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <OnPlain
        caption="Advanced mode on"
        entries={[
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
            advanced: "Screen composed. Tools: timers.set_timer",
          },
          {
            kind: "message",
            id: "3",
            side: "me",
            text: "Add milk to the list",
          },
          {
            kind: "message",
            id: "4",
            side: "assistant",
            text: "Milk is on the shopping list.",
            advanced: "Tools: lists.add_item",
          },
        ]}
      />
    </Backdrop>
  ),
};

export const HomeCannotBeReached: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  name: "Home cannot be reached",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div style={{ width: 340 }}>
        <Cell caption="A line at the foot of the thread">
          <Glass thick className="flex h-[300px] w-full flex-col gap-3 p-3">
            <Conversation
              textSize="small"
              className="mb-auto"
              unreachable
              entries={[
                ...timerAsk,
                {
                  kind: "message",
                  id: "3",
                  side: "me",
                  text: "Add milk to the list",
                },
              ]}
            />
            <ChatBar inColumn unreachable />
          </Glass>
        </Cell>
      </div>
    </Backdrop>
  ),
};

const older: ConversationEntry[] = [
  ...short.slice(0, 3),
  {
    kind: "message",
    id: "4",
    side: "assistant",
    text: "Milk is on the shopping list.",
  },
  {
    kind: "message",
    id: "5",
    side: "me",
    text: "Is the pasta timer still running?",
  },
  {
    kind: "message",
    id: "6",
    side: "assistant",
    text: "Yes. It has seven minutes left.",
  },
  { kind: "message", id: "7", side: "me", text: "Thanks" },
];

export const Scrolling: Story = {
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className={wrap}>
        {[true, false].map((fade) => (
          <div key={String(fade)} style={{ width: 340 }}>
            <Cell caption={fade ? "A fade at the top" : "Other: a hard cut"}>
              <Glass thick className="flex h-[225px] w-full flex-col p-3">
                <Conversation
                  textSize="small"
                  className="flex-1"
                  fade={fade}
                  entries={older}
                />
              </Glass>
            </Cell>
          </div>
        ))}
      </div>
    </Backdrop>
  ),
};

function Live() {
  const [entries, setEntries] = useState<ConversationEntry[]>(short);
  return (
    <Surface className="flex h-[360px] w-[380px] flex-col gap-3 p-3">
      <Conversation entries={entries} className="flex-1" />
      <ChatBar
        onSend={(text) =>
          setEntries((now) => [
            ...now,
            { kind: "message", id: String(now.length + 1), side: "me", text },
          ])
        }
      />
    </Surface>
  );
}

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Live />
    </Backdrop>
  ),
};

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Backdrop className="rounded-lg p-3">
        <Surface className="p-3">
          <Conversation
            entries={[
              { kind: "day", id: "d", label: "Today" },
              ...timerAsk,
              { kind: "card", id: "c", card: <StandInRow /> },
              {
                kind: "message",
                id: "3",
                side: "me",
                text: "Remind Alex about the bin",
                notSent: true,
              },
            ]}
            listening
          />
        </Surface>
      </Backdrop>
    </StoryGrid>
  ),
};

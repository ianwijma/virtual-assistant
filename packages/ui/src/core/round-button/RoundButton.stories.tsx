import {
  ArrowUp,
  ChatCircle,
  ClosedCaptioning,
  Microphone,
  MicrophoneSlash,
  PhoneDisconnect,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Avatar } from "../avatar/Avatar";
import { LevelBars } from "../progress/Progress";
import { Cell, Cells } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Wallpaper } from "../surface/Surface";
import {
  RoundButton,
  type RoundButtonProps,
  RoundButtonRow,
  type RoundButtonSize,
} from "./RoundButton";

const meta: Meta<typeof RoundButton> = {
  title: "Core/Round button",
  component: RoundButton,
  args: { icon: <ChatCircle /> },
};
export default meta;
type Story = StoryObj<typeof RoundButton>;

function Ground({ children }: { children: ReactNode }) {
  return <Backdrop className="rounded-xl p-6">{children}</Backdrop>;
}

function Caption({ children }: { children: ReactNode }) {
  return <span className="type-label text-text-2">{children}</span>;
}

/** A specimen with its name centred under it, as the page's kinds are. */
function CentredCell({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <figure className="m-[0] flex flex-col items-center gap-[6px]">
      {children}
      <figcaption className="type-label text-text-2">{caption}</figcaption>
    </figure>
  );
}

export const Kinds: Story = {
  render: () => (
    <Ground>
      <div className="flex flex-wrap items-start gap-4">
        <CentredCell caption="Glass">
          <RoundButton icon={<Microphone />} caption="Mute" />
        </CentredCell>
        <CentredCell caption="On (accent)">
          <RoundButton icon={<ChatCircle />} caption="Chat" on />
        </CentredCell>
        <CentredCell caption="Muted">
          <RoundButton icon={<MicrophoneSlash />} caption="Muted" muted />
        </CentredCell>
        <CentredCell caption="End (danger)">
          <RoundButton icon={<PhoneDisconnect />} caption="End" kind="end" />
        </CentredCell>
        <CentredCell caption="Talk (the one wide form)">
          <RoundButton icon={<Microphone />} kind="wide">
            Talk
          </RoundButton>
        </CentredCell>
        <CentredCell caption="Captions on, small">
          <RoundButton
            icon={<ClosedCaptioning />}
            caption="Captions"
            size="small"
            on
          />
        </CentredCell>
      </div>
    </Ground>
  ),
};

// Pointed at, pressed and focus are stills from the pseudo-states addon.
const stateCells = [
  ["rest", "Rest"],
  ["hover", "Pointed at"],
  ["active", "Pressed"],
  ["focus", "Focus"],
  ["disabled", "Disabled"],
] as const;

const mutedCaptions: Record<(typeof stateCells)[number][0], string> = {
  rest: "Muted",
  hover: "Muted, pointed at",
  active: "Muted, pressed",
  focus: "Muted, focus",
  disabled: "Muted, disabled",
};

// Each row of the page: the props of its button.
const stateRows: [string, Partial<RoundButtonProps>][] = [
  ["glass", { icon: <ChatCircle />, "aria-label": "Chat" }],
  ["on", { icon: <ChatCircle />, on: true, "aria-label": "Chat" }],
  ["end", { icon: <PhoneDisconnect />, kind: "end", "aria-label": "End" }],
  ["wide", { icon: <Microphone />, kind: "wide", children: "Talk" }],
  ["muted", { icon: <MicrophoneSlash />, muted: true, "aria-label": "Mute" }],
];

export const States: Story = {
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="active"]'],
      focusVisible: ['[data-state="focus"]'],
    },
  },
  render: () => (
    <Ground>
      <div className="flex flex-col gap-4">
        {stateRows.map(([name, props]) => (
          <Cells key={name}>
            {stateCells.map(([state, caption]) => (
              <Cell
                key={state}
                caption={name === "muted" ? mutedCaptions[state] : caption}
              >
                <RoundButton
                  icon={props.icon}
                  {...props}
                  data-state={state}
                  disabled={state === "disabled"}
                />
              </Cell>
            ))}
          </Cells>
        ))}
      </div>
    </Ground>
  ),
};

function SizeCells() {
  const sizes: [RoundButtonSize, string][] = [
    ["small", "Small"],
    ["regular", "Regular"],
    ["large", "Large"],
  ];
  return (
    <Cells>
      {sizes.map(([size, caption]) => (
        <Cell key={size} caption={caption}>
          <RoundButton size={size} icon={<ChatCircle />} aria-label="Chat" />
        </Cell>
      ))}
      {sizes.map(([size, caption]) => (
        <Cell key={size} caption={caption}>
          <RoundButton
            size={size}
            kind="end"
            icon={<PhoneDisconnect />}
            aria-label="End"
          />
        </Cell>
      ))}
    </Cells>
  );
}

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <div className="flex flex-col gap-4">
      <Ground>
        <SizeCells />
      </Ground>
      <div className="compact">
        <Ground>
          <SizeCells />
        </Ground>
      </div>
    </div>
  ),
};

function CallRow({ large, muted, chat }: CallProps) {
  const size = large ? "large" : "regular";
  return (
    <RoundButtonRow large={large}>
      {muted ? (
        <RoundButton
          size={size}
          icon={<MicrophoneSlash />}
          caption="Muted"
          muted
        />
      ) : (
        <RoundButton size={size} icon={<Microphone />} caption="Mute" />
      )}
      <RoundButton size={size} icon={<ChatCircle />} caption="Chat" on={chat} />
      <RoundButton
        size={size}
        icon={<PhoneDisconnect />}
        caption="End"
        kind="end"
      />
    </RoundButtonRow>
  );
}
type CallProps = { large?: boolean; muted?: boolean; chat?: boolean };

export const TheThreeButtonsOfACall: Story = {
  name: "The three buttons of a call",
  render: () => (
    <div className="flex flex-col gap-4">
      <Ground>
        <div className="flex flex-col gap-3">
          <CallRow />
          <Caption>Phone, regular</Caption>
          <CallRow muted chat />
          <Caption>Phone, muted, with the chat shown</Caption>
          <CallRow large />
          <Caption>Tablet, large</Caption>
        </div>
      </Ground>
      {/* The page draws the wallpaper in light only. */}
      <Wallpaper className="light flex flex-col gap-6 rounded-xl p-6 text-text">
        <CallRow />
        <Caption>
          On a wallpaper: the same words, on the same small glass ground
        </Caption>
        <CallRow large muted />
      </Wallpaper>
    </div>
  ),
};

const bar = "flex items-center gap-2 rounded-xl px-3 py-2";

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Ground>
      <div className="flex flex-col gap-3">
        <Glass className={bar}>
          <Avatar size={44} name="Juno">
            J
          </Avatar>
          <span className="min-w-[0] flex-1">
            <b className="type-body-strong">Juno</b>
            <br />
            <span className="type-label text-text-2">Listening</span>
          </span>
          <LevelBars speaking heights={[40, 90, 60, 100, 50]} />
          <RoundButton
            size="small"
            icon={<Microphone />}
            aria-label="Mute"
            title="Mute"
          />
          <RoundButton
            size="small"
            kind="end"
            icon={<PhoneDisconnect />}
            aria-label="End"
            title="End"
          />
        </Glass>
        <Caption>The folded call, on a phone</Caption>
        <Glass className={bar}>
          <RoundButton
            size="small"
            icon={<Microphone />}
            aria-label="Mute"
            title="Mute"
          />
          <span className="type-label min-w-[0] flex-1 text-text-2">
            Message Juno
          </span>
          <RoundButton
            size="small"
            on
            icon={<ClosedCaptioning />}
            aria-label="Captions"
            title="Captions"
          />
          <RoundButton
            size="small"
            kind="primary"
            icon={<ArrowUp />}
            aria-label="Send"
            title="Send"
          />
        </Glass>
        <Caption>
          The end of the chat bar, with the captions switch on and a send button
        </Caption>
        <Glass className="flex w-[340px] flex-col items-center gap-3 px-8 py-6 text-center">
          <span className="type-body-strong">Tap and say what you need.</span>
          <RoundButton icon={<Microphone />} kind="wide">
            Talk
          </RoundButton>
          <span className="type-label text-text-2">
            Guests get guest-level answers.
          </span>
        </Glass>
        <Caption>
          The voice page: Talk, the one wide button, under the figure
        </Caption>
      </div>
    </Ground>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Backdrop className="rounded-lg p-3">
        <div className="flex flex-wrap items-start gap-3">
          <RoundButton icon={<Microphone />} caption="Mute" />
          <RoundButton icon={<ChatCircle />} caption="Chat" on />
          <RoundButton icon={<MicrophoneSlash />} caption="Muted" muted />
          <RoundButton icon={<PhoneDisconnect />} caption="End" kind="end" />
          <RoundButton icon={<Microphone />} kind="wide">
            Talk
          </RoundButton>
          <RoundButton icon={<ChatCircle />} caption="Chat" disabled />
        </div>
      </Backdrop>
    </StoryGrid>
  ),
};

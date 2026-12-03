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
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Wallpaper } from "../surface/Surface";
import {
  RoundButton,
  RoundButtonItem,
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

const row = "flex flex-wrap items-start gap-6";

function Ground({ children }: { children: ReactNode }) {
  return <Backdrop className="rounded-lg p-6">{children}</Backdrop>;
}

function Caption({ children }: { children: ReactNode }) {
  return <span className="type-label text-text-2">{children}</span>;
}

export const Kinds: Story = {
  render: () => (
    <Ground>
      <div className={`${row} justify-center`}>
        <RoundButton icon={<Microphone />} caption="Mute" />
        <RoundButton icon={<ChatCircle />} caption="Chat" on />
        <RoundButton icon={<MicrophoneSlash />} caption="Muted" muted />
        <RoundButton icon={<PhoneDisconnect />} caption="End" kind="end" />
        <RoundButton icon={<Microphone />} kind="wide">
          Talk
        </RoundButton>
        <RoundButton
          icon={<ClosedCaptioning />}
          caption="Captions"
          size="small"
          on
        />
      </div>
    </Ground>
  ),
};

export const States: Story = {
  render: () => (
    <Ground>
      <div className="flex flex-col gap-6">
        <div className={row}>
          <RoundButton icon={<ChatCircle />} />
          <RoundButton icon={<ChatCircle />} disabled />
          <RoundButton icon={<ChatCircle />} on />
          <RoundButton icon={<ChatCircle />} on disabled />
        </div>
        <div className={row}>
          <RoundButton icon={<PhoneDisconnect />} kind="end" />
          <RoundButton icon={<PhoneDisconnect />} kind="end" disabled />
          <RoundButton icon={<Microphone />} kind="wide">
            Talk
          </RoundButton>
          <RoundButton icon={<Microphone />} kind="wide" disabled>
            Talk
          </RoundButton>
        </div>
        <div className={row}>
          <RoundButton icon={<MicrophoneSlash />} muted />
          <RoundButton icon={<MicrophoneSlash />} muted disabled />
          <RoundButton icon={<Microphone />} caption="Mute" disabled />
        </div>
      </div>
    </Ground>
  ),
};

function SizeRow() {
  const sizes: RoundButtonSize[] = ["small", "regular", "large"];
  return (
    <div className={row}>
      {sizes.map((size) => (
        <RoundButton key={size} size={size} icon={<ChatCircle />} />
      ))}
      {sizes.map((size) => (
        <RoundButton
          key={size}
          size={size}
          kind="end"
          icon={<PhoneDisconnect />}
        />
      ))}
    </div>
  );
}

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <div className="flex flex-col gap-6">
      <Ground>
        <SizeRow />
      </Ground>
      <Ground>
        <div className="compact">
          <SizeRow />
        </div>
      </Ground>
    </div>
  ),
};

export const TheThreeButtonsOfACall: Story = {
  name: "The three buttons of a call",
  render: () => (
    <div className="flex flex-col gap-6">
      <Ground>
        <div className="flex flex-col items-center gap-3">
          <RoundButtonRow>
            <RoundButton icon={<Microphone />} caption="Mute" />
            <RoundButton icon={<ChatCircle />} caption="Chat" />
            <RoundButton icon={<PhoneDisconnect />} caption="End" kind="end" />
          </RoundButtonRow>
          <Caption>Phone, regular</Caption>
          <RoundButtonRow>
            <RoundButton icon={<MicrophoneSlash />} caption="Muted" muted />
            <RoundButton icon={<ChatCircle />} caption="Chat" on />
            <RoundButton icon={<PhoneDisconnect />} caption="End" kind="end" />
          </RoundButtonRow>
          <Caption>Phone, muted, with the chat shown</Caption>
          <RoundButtonRow large>
            <RoundButton size="large" icon={<Microphone />} caption="Mute" />
            <RoundButton size="large" icon={<ChatCircle />} caption="Chat" />
            <RoundButton
              size="large"
              icon={<PhoneDisconnect />}
              caption="End"
              kind="end"
            />
          </RoundButtonRow>
          <Caption>Tablet, large</Caption>
        </div>
      </Ground>
      <Wallpaper className="flex flex-col items-center gap-6 rounded-lg p-6">
        <RoundButtonRow>
          <RoundButton icon={<Microphone />} caption="Mute" />
          <RoundButton icon={<ChatCircle />} caption="Chat" />
          <RoundButton icon={<PhoneDisconnect />} caption="End" kind="end" />
        </RoundButtonRow>
        <Caption>
          On a wallpaper: the same words, on the same small glass ground
        </Caption>
        <RoundButtonRow large>
          <RoundButton
            size="large"
            icon={<MicrophoneSlash />}
            caption="Muted"
            muted
          />
          <RoundButton size="large" icon={<ChatCircle />} caption="Chat" />
          <RoundButton
            size="large"
            icon={<PhoneDisconnect />}
            caption="End"
            kind="end"
          />
        </RoundButtonRow>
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
          {/* A stand-in for the avatar of the assistant. */}
          <span className="size-control flex-none rounded-full [background:linear-gradient(135deg,var(--accent)_50%,var(--accent-2)_50%)]" />
          <span className="min-w-0 flex-1">
            <b className="type-body-strong">Juno</b>
            <br />
            <span className="type-label text-text-2">Listening</span>
          </span>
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
          <span className="type-label min-w-0 flex-1 text-text-2">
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
          <RoundButtonItem>
            <RoundButton icon={<ChatCircle />} disabled />
          </RoundButtonItem>
        </div>
      </Backdrop>
    </StoryGrid>
  ),
};

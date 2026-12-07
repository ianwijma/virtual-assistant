import {
  ChatCircle,
  ClosedCaptioning,
  Microphone,
  MicrophoneSlash,
  PhoneDisconnect,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Character } from "../../../core/avatar/Avatar";
import {
  RoundButton,
  RoundButtonRow,
} from "../../../core/round-button/RoundButton";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, Cells, OnBackdrop } from "../../../core/story/stories";
import { Backdrop, Glass } from "../../../core/surface/Surface";
import { CallHeader, type CallPerson } from "../call-header/CallHeader";
import { StandInCallSheet } from "../conversation/StandInCard";
import { inLightAndDark } from "../LightAndDark";
import {
  CallCaptionsButton,
  CallCaptionsLine,
  CallControls,
  type CallControlsProps,
} from "./CallControls";

const meta: Meta<typeof CallControls> = {
  title: "Composed/Call controls",
  component: CallControls,
};
export default meta;
type Story = StoryObj<typeof CallControls>;

// The page gives the ember to the chip alone: the state dot keeps the default accent.
const alex: CallPerson = { name: "Alex", photo: true };
const pasta = { said: "Your pasta timer has", now: "seven minutes left." };

const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

// Stand-ins for the screen and for the whole figure: this page only.
const phone = "h-[540px] w-[300px]";
const tablet = "h-[540px] w-[860px] max-w-full";

function Screen({
  className,
  children,
}: {
  className: string;
  children: ReactNode;
}) {
  return (
    <Backdrop
      className={`relative flex-none overflow-hidden rounded-lg border border-solid border-line ${className}`}
    >
      {children}
    </Backdrop>
  );
}

type PhoneProps = {
  state?: "listening" | "thinking" | "speaking" | "muted";
  controls?: CallControlsProps;
  captionsOn?: boolean;
  unreachable?: boolean;
  fallback?: "no-blur";
  /** What the screen puts above the buttons: a sheet, in the page. */
  children?: ReactNode;
};

function PhoneCall({
  state = "listening",
  controls,
  captionsOn,
  unreachable,
  fallback,
  children,
}: PhoneProps) {
  return (
    <Screen className={phone}>
      <div className="absolute top-5 right-[0] left-[0] flex justify-center">
        <CallHeader
          name="Juno"
          state={state}
          time={state === "listening" ? "02:14" : undefined}
        />
      </div>
      <Character
        size={104}
        className="absolute right-[0] left-[0] mx-auto w-max"
        style={{ top: 92 }}
      />
      <div className="absolute top-3 right-3 z-[2]">
        <CallCaptionsButton on={captionsOn} disabled={unreachable} />
      </div>
      <div className="absolute right-[0] bottom-5 left-[0] z-[2]">
        <CallControls
          unreachable={unreachable}
          fallback={fallback}
          captions={captionsOn ? pasta : undefined}
          {...controls}
        />
      </div>
      {children}
    </Screen>
  );
}

export const TheThreeButtons: Story = {
  name: "The three buttons",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <OnBackdrop>
      <Cells align="top">
        <Cell caption="Rest">
          <CallControls />
        </Cell>
        <Cell caption="Muted">
          <CallControls muted />
        </Cell>
        <Cell caption="Chat shown">
          <CallControls chatShown />
        </Cell>
        <Cell caption="Muted, with Chat shown">
          <CallControls muted chatShown />
        </Cell>
      </Cells>
    </OnBackdrop>
  ),
};

export const OnAPhone: Story = {
  name: "On a phone",
  render: () => (
    <div className="flex flex-col gap-4">
      <div className="light">
        <Cells align="top">
          <Cell caption="Captions off">
            <PhoneCall />
          </Cell>
          <Cell caption="Captions on, speaking">
            <PhoneCall captionsOn state="speaking" />
          </Cell>
          <Cell caption="Muted, captions on">
            <PhoneCall state="muted" captionsOn controls={{ muted: true }} />
          </Cell>
        </Cells>
      </div>
      <div className="dark rounded-xl bg-bg p-6 text-text">
        <Cells align="top">
          <Cell caption="Captions off">
            <PhoneCall />
          </Cell>
          <Cell caption="Captions on, speaking">
            <PhoneCall captionsOn state="speaking" />
          </Cell>
          <Cell caption="Muted, captions on">
            <PhoneCall state="muted" captionsOn controls={{ muted: true }} />
          </Cell>
        </Cells>
      </div>
    </div>
  ),
};

export const UnderASheet: Story = {
  name: "Under a sheet",
  render: () => (
    <div className="flex flex-col gap-4">
      <div className="light">
        <Cells align="top">
          <Cell caption="Phone: the sheet above the buttons">
            <PhoneCall>
              <StandInCallSheet />
            </PhoneCall>
          </Cell>
          <Cell caption="Muted, captions on">
            <PhoneCall state="muted" captionsOn controls={{ muted: true }}>
              <StandInCallSheet />
            </PhoneCall>
          </Cell>
        </Cells>
      </div>
      <div className="dark rounded-xl bg-bg p-6 text-text">
        <Cells align="top">
          <Cell caption="Phone: the sheet above the buttons">
            <PhoneCall>
              <StandInCallSheet />
            </PhoneCall>
          </Cell>
          <Cell caption="Muted, captions on">
            <PhoneCall state="muted" captionsOn controls={{ muted: true }}>
              <StandInCallSheet />
            </PhoneCall>
          </Cell>
        </Cells>
      </div>
    </div>
  ),
};

function TabletStage({
  columnShown,
  muted,
  captionsOn,
}: {
  columnShown?: boolean;
  muted?: boolean;
  captionsOn?: boolean;
}) {
  return (
    <Screen className={tablet}>
      <div
        className={`absolute top-[0] bottom-[0] left-[0] ${columnShown ? "w-[62%]" : "w-full"}`}
      >
        <div className="absolute top-5 left-5">
          <CallHeader
            wide
            far
            name="Juno"
            state={muted ? "muted" : "listening"}
            time={muted ? undefined : "02:14"}
            person={alex}
            chipClassName="accent-ember"
          />
        </div>
        <Character
          size={104}
          className="absolute right-[0] left-[0] mx-auto w-max"
          style={{ top: 84 }}
        />
        <div className="absolute top-3 right-3 z-[2]">
          <CallCaptionsButton size="large" on={captionsOn} />
        </div>
        <div className="absolute right-[0] bottom-5 left-[0] z-[2]">
          <CallControls
            size="large"
            muted={muted}
            chatShown={columnShown}
            captions={captionsOn ? pasta : undefined}
          />
        </div>
      </div>
      {columnShown ? (
        <Glass
          thick
          className="absolute top-3 right-3 bottom-3 flex w-[34%] flex-col justify-end gap-2 p-3 type-heading"
        >
          <span className="self-end rounded-lg bg-accent px-4 py-3 text-on-accent">
            How long is left on the pasta?
          </span>
          <span className="self-start rounded-lg bg-control px-4 py-3">
            Seven minutes.
          </span>
        </Glass>
      ) : null}
    </Screen>
  );
}

export const OnTheTabletStage: Story = {
  name: "On the tablet stage",
  render: () => (
    <div className="flex flex-col gap-4">
      <div className="light">
        <Cells align="top">
          <Cell
            caption="Column shown (the first state): Chat is on"
            width={860}
          >
            <TabletStage columnShown />
          </Cell>
          <Cell caption="Column hidden, captions on" width={860}>
            <TabletStage captionsOn />
          </Cell>
        </Cells>
      </div>
      <div className="dark rounded-xl bg-bg p-6 text-text">
        <Cells align="top">
          <Cell caption="Column shown, muted" width={860}>
            <TabletStage columnShown muted />
          </Cell>
          <Cell caption="Column hidden" width={860}>
            <TabletStage />
          </Cell>
        </Cells>
      </div>
    </div>
  ),
};

export const WhenHomeCannotBeReached: Story = {
  name: "When home cannot be reached",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <div>
      <Cell caption="Out of reach: only Chat works">
        <PhoneCall state="thinking" unreachable />
      </Cell>
    </div>
  ),
};

export const OneSizeOnAScreen: Story = {
  name: "One size on a screen",
  decorators: [inLightAndDark],
  parameters: { ownScheme: true },
  render: () => (
    <div className="flex flex-col gap-4">
      <OnBackdrop>
        <Cells align="top">
          <Cell caption="Phone and voice page: regular">
            <CallControls />
          </Cell>
          <Cell caption="Tablet: large">
            <CallControls size="large" />
          </Cell>
          <Cell caption="Fold: small, no words">
            <RoundButtonRow>
              <RoundButton
                size="small"
                icon={<Microphone />}
                aria-label="Mute"
              />
              <RoundButton
                size="small"
                kind="end"
                icon={<PhoneDisconnect />}
                aria-label="End"
              />
            </RoundButtonRow>
          </Cell>
          <Cell caption="Voice page before a call: the core Talk pill">
            <Glass className="flex w-[300px] flex-col items-center gap-3 px-8 py-6 text-center">
              <span className="type-body-strong">
                Tap and say what you need.
              </span>
              <RoundButton icon={<Microphone />} kind="wide">
                Talk
              </RoundButton>
            </Glass>
          </Cell>
        </Cells>
      </OnBackdrop>
      <div className="compact">
        <OnBackdrop>
          <Cell caption="Compact: regular">
            <CallControls />
          </Cell>
        </OnBackdrop>
      </div>
    </div>
  ),
};

export const PressedAndFocus: Story = {
  name: "Pressed and focus",
  decorators: [inLightAndDark],
  parameters: { ...pseudo, ownScheme: true },
  render: () => (
    <OnBackdrop>
      <Cells align="top">
        <Cell caption="Mute and End pressed; Chat and Captions in focus">
          <RoundButtonRow>
            <RoundButton
              icon={<Microphone />}
              caption="Mute"
              data-state="active"
            />
            <RoundButton
              icon={<ChatCircle />}
              caption="Chat"
              data-state="focus"
            />
            <RoundButton
              icon={<PhoneDisconnect />}
              caption="End"
              kind="end"
              data-state="active"
            />
            <RoundButton
              icon={<ClosedCaptioning />}
              caption="Captions"
              on
              data-state="focus"
            />
          </RoundButtonRow>
        </Cell>
        <Cell caption="Muted, pressed and in focus">
          <RoundButtonRow>
            <RoundButton
              icon={<MicrophoneSlash />}
              caption="Muted"
              muted
              data-state="active"
            />
            <RoundButton
              icon={<MicrophoneSlash />}
              caption="Muted"
              muted
              data-state="focus"
            />
          </RoundButtonRow>
        </Cell>
      </Cells>
    </OnBackdrop>
  ),
};

export const WhereBlurIsNotPossible: Story = {
  name: "Where blur is not possible",
  render: () => (
    <div className="light">
      <Cells align="top">
        <Cell caption="No blur, captions on">
          <PhoneCall captionsOn state="speaking" fallback="no-blur" />
        </Cell>
        <Cell caption="No blur, muted">
          <PhoneCall
            state="muted"
            fallback="no-blur"
            controls={{ muted: true, chatShown: true }}
          />
        </Cell>
      </Cells>
    </div>
  ),
};

export const TheLineOfWords: Story = {
  name: "The line of words",
  render: () => (
    <OnBackdrop>
      <Cells align="top">
        <Cell caption="At most 320 wide">
          <CallCaptionsLine {...pasta} />
        </Cell>
        <Cell caption="Across a room: heading type, up to 448">
          <CallCaptionsLine far {...pasta} />
        </Cell>
      </Cells>
    </OnBackdrop>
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
          <CallControls captions={pasta} />
          <CallControls muted chatShown unreachable />
        </div>
      </Backdrop>
    </StoryGrid>
  ),
};

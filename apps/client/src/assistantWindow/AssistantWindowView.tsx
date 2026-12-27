import {
  ArrowsInSimple,
  ArrowsOutSimple,
  Microphone,
  MicrophoneSlash,
  Minus,
  PhoneDisconnect,
  X,
} from "@heem/assets/icons";
import { type AssistantChoice, AssistantNameMenu } from "@heem/screens";
import {
  Backdrop,
  type CallState,
  CallStateLine,
  RoundButton,
  RoundButtonRow,
  StageColumn,
  type StageColumnProps,
} from "@heem/ui";
import type { ReactNode } from "react";
import type { WindowSize } from "./assistantWindow";

export type AssistantWindowViewProps = {
  size: WindowSize;
  assistantName: string;
  /** With several, the name opens a menu of them. None while one is talked to. */
  assistants?: AssistantChoice[];
  assistantId?: string;
  onChooseAssistant?: (assistantId: string) => void;
  /**
   * The whole figure, for the small and the large window. In the large one it
   * is as high as `var(--figure-height)`, which follows the window.
   */
  figure: ReactNode;
  /** The animated face, for the bar. */
  face: ReactNode;
  state: CallState;
  /** The length of the conversation, such as "02:14". */
  time?: string;
  /** What the assistant says now, for a bar with words. */
  words?: string;
  /** Home cannot be reached: nothing can be started. */
  unreachable?: boolean;
  /** This computer has no assistant: there is nobody to talk or type to. */
  noAssistant?: boolean;
  /** A conversation is on: Mute and End show in place of the start button. */
  talking: boolean;
  muted: boolean;
  onStart: () => void;
  onMute: () => void;
  onEnd: () => void;
  onSize: (size: WindowSize) => void;
  onClose: () => void;
  /** A card under the figure of the large window. */
  belowFigure?: ReactNode;
  conversation: StageColumnProps["conversation"];
  /** What the next words are about, above the chat bar. */
  aboutRow?: ReactNode;
  chatBar: StageColumnProps["chatBar"];
};

// The window has no title bar: it is moved by what is not a button.
const drag = { "data-tauri-drag-region": "" };

/** The assistant's window in one of its three sizes. It fills the window. */
export function AssistantWindowView(props: AssistantWindowViewProps) {
  const { size, assistantName, state, time, unreachable, talking } = props;
  // Why nothing can be started, in a few words.
  const blocked = unreachable
    ? "Cannot reach home"
    : props.noAssistant && !talking
      ? "No assistant here"
      : undefined;
  const cannotStart = blocked !== undefined;
  const stateLine = (
    // A screen reader says each change of the state.
    <span role="status" className="flex min-w-[0]" {...drag}>
      {blocked ? (
        <span className="truncate type-label text-text-2">{blocked}</span>
      ) : (
        <CallStateLine
          state={state}
          time={time}
          className="pointer-events-none"
        />
      )}
    </span>
  );
  const muteButton = (large: boolean) => {
    const word = props.muted ? "Muted" : "Mute";
    return (
      <RoundButton
        size={large ? "regular" : "small"}
        icon={props.muted ? <MicrophoneSlash /> : <Microphone />}
        muted={props.muted}
        aria-label={word}
        title={large ? undefined : word}
        caption={large ? word : undefined}
        onClick={props.onMute}
      />
    );
  };
  const closeButton = (
    <RoundButton
      size="small"
      icon={<X />}
      aria-label="Close"
      title="Close"
      onClick={props.onClose}
    />
  );

  if (size === "bar") {
    return (
      <Backdrop
        className="flex h-screen w-screen select-none items-center gap-3 overflow-hidden rounded-full pr-3 pl-1"
        {...drag}
      >
        <span aria-hidden="true" className="pointer-events-none flex-none">
          {props.face}
        </span>
        <span className="flex min-w-[0] flex-1 flex-col" {...drag}>
          <span
            className="pointer-events-none truncate type-body-strong text-text"
            dir="auto"
          >
            {assistantName}
          </span>
          {props.words && talking ? (
            <span
              className="pointer-events-none truncate type-label text-text-2"
              dir="auto"
            >
              {props.words}
            </span>
          ) : (
            stateLine
          )}
        </span>
        <span className="flex flex-none gap-1">
          {talking ? (
            muteButton(false)
          ) : (
            <RoundButton
              size="small"
              kind="primary"
              icon={<Microphone />}
              aria-label="Start a conversation"
              title="Start a conversation"
              disabled={cannotStart}
              onClick={props.onStart}
            />
          )}
          <RoundButton
            size="small"
            icon={<ArrowsOutSimple />}
            aria-label="Larger"
            title="Larger"
            onClick={() => props.onSize("small")}
          />
          {closeButton}
        </span>
      </Backdrop>
    );
  }

  const large = size === "large";
  const header = (
    <div
      className="relative z-10 flex flex-none items-start justify-between gap-2 p-3"
      {...drag}
    >
      <div className="flex min-w-[0] flex-col gap-[2px]" {...drag}>
        <AssistantNameMenu
          assistants={props.assistants ?? []}
          assistantId={props.assistantId ?? ""}
          assistantName={assistantName}
          onChooseAssistant={props.onChooseAssistant}
          className="type-heading text-text"
        />
        {stateLine}
      </div>
      <div className="flex flex-none items-center gap-1">
        <RoundButton
          size="small"
          icon={<Minus />}
          aria-label="Only the bar"
          title="Only the bar"
          onClick={() => props.onSize("bar")}
        />
        <RoundButton
          size="small"
          icon={large ? <ArrowsInSimple /> : <ArrowsOutSimple />}
          aria-label={large ? "Smaller, without the chat" : "Larger, with chat"}
          title={large ? "Smaller, without the chat" : "Larger, with chat"}
          onClick={() => props.onSize(large ? "small" : "large")}
        />
        {closeButton}
      </div>
    </div>
  );
  const assistant = (
    <>
      <div
        className="flex min-h-[0] flex-1 items-center justify-center"
        {...drag}
      >
        {talking ? (
          <div
            className={`pointer-events-none flex max-h-full max-w-full transition-[filter] duration-base ${
              props.muted ? "brightness-50 saturate-50" : ""
            }`}
          >
            {props.figure}
          </div>
        ) : (
          <button
            type="button"
            aria-label={`Start a conversation with ${assistantName}`}
            disabled={cannotStart}
            onClick={props.onStart}
            className="flex max-h-full max-w-full cursor-pointer border-0 bg-transparent p-[0px] outline-solid outline-transparent outline-focus focus-visible:outline-accent disabled:cursor-default"
          >
            {props.figure}
          </button>
        )}
      </div>
      {large && props.belowFigure ? (
        <div className="max-w-[380px] flex-none self-center px-3 pb-3 empty:hidden">
          {props.belowFigure}
        </div>
      ) : null}
      {/* As high in both, so that the figure stays in its place. */}
      <div className="flex h-[74px] flex-none justify-center" {...drag}>
        {talking ? (
          <RoundButtonRow>
            {muteButton(true)}
            <RoundButton
              kind="end"
              icon={<PhoneDisconnect />}
              caption="End"
              onClick={props.onEnd}
            />
          </RoundButtonRow>
        ) : (
          <RoundButton
            kind="wide"
            className="mt-2"
            icon={<Microphone />}
            disabled={cannotStart}
            onClick={props.onStart}
          >
            Start a conversation
          </RoundButton>
        )}
      </div>
    </>
  );

  return (
    <Backdrop className="flex h-screen w-screen select-none flex-col overflow-hidden rounded-xl">
      {header}
      {large ? (
        // Wider than high: the chat at the right. Higher than wide: under it.
        // The figure takes the height and the width that the chat leaves it.
        <div className="flex min-h-[0] flex-1 flex-row gap-3 px-3 pb-3 [--figure-height:min(50dvh,420px,calc(100vw-340px))] portrait:flex-col portrait:[--figure-height:min(calc(50dvh-130px),420px,calc(100vw-60px))]">
          <div className="flex min-h-[0] min-w-[0] flex-1 flex-col">
            {assistant}
          </div>
          <StageColumn
            className="w-[clamp(280px,45%,400px)]! flex-none select-text portrait:h-1/2 portrait:w-full!"
            conversation={props.conversation}
            chatBar={
              props.noAssistant && !unreachable
                ? {
                    ...props.chatBar,
                    unreachable: true,
                    unreachablePlaceholder: "No assistant here",
                  }
                : props.chatBar
            }
            unreachable={unreachable || undefined}
          >
            {props.aboutRow}
          </StageColumn>
        </div>
      ) : (
        <div className="flex min-h-[0] flex-1 flex-col pb-3">{assistant}</div>
      )}
    </Backdrop>
  );
}

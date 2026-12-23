// The media player as it is drawn: the row and the opened sheet. They take
// what to show and say what was touched. `MediaPlayer.tsx` ties them to the
// playback of the app.

import {
  ArrowRight,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  SpeakerHigh,
  SpeakerSlash,
  VideoCamera,
} from "@heem/assets/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Card } from "../../composed/frames/card/Card";
import { Sheet } from "../../composed/frames/sheet/Sheet";
import { Button } from "../../core/button/Button";
import { Icon } from "../../core/icon/Icon";
import { Loader } from "../../core/progress/Progress";
import {
  RoundButton,
  RoundButtonRow,
} from "../../core/round-button/RoundButton";
import { RowEnd } from "../../core/row/Row";
import { cx } from "../../core/shared/hooks";
import { Slider } from "../../core/slider/Slider";
import type { PlayerItem, PlayerState } from "./playback";

/** How far a touch on the picture skips. */
const skipSeconds = 10;
/** How long the mark of a skip shows. */
const markMs = 1000;

/** A time as 1:52, or 1:02:03 from an hour on. */
export function clockTime(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  const two = (value: number) => String(value).padStart(2, "0");
  const minutes = Math.floor(whole / 60) % 60;
  const hours = Math.floor(whole / 3600);
  return hours > 0
    ? `${hours}:${two(minutes)}:${two(whole % 60)}`
    : `${minutes}:${two(whole % 60)}`;
}

function secondsLeft(state: PlayerState): number | undefined {
  // Both in whole seconds, so that played and left add up to the length.
  return state.durationSeconds === undefined
    ? undefined
    : Math.max(
        0,
        Math.floor(state.durationSeconds) - Math.floor(state.positionSeconds),
      );
}

/** The second line of the row. */
function statusWords(state: PlayerState): string {
  if (state.status === "unplayable" || state.couldNotPlay) {
    return "Could not play";
  }
  if (state.isYoutube) return state.youtubeFrameAddress ? "Open" : "Closed";
  if (state.status === "waiting") return "Loading";
  const word = state.status === "playing" ? "Playing" : "Paused";
  const left = secondsLeft(state);
  return left === undefined ? word : `${word}, ${clockTime(left)} left`;
}

/**
 * A button that is off for now, or since the last track came. It takes no press
 * but keeps the focus, which `disabled` would take from who works with keys.
 */
function press(off: boolean, onClick: (() => void) | null | undefined) {
  const still = off || !onClick;
  return {
    "aria-disabled": still || undefined,
    onClick: still ? undefined : onClick,
  };
}

function KindIcon({ item }: { item: PlayerItem }) {
  return (
    <Icon icon={item.media_kind === "video" ? VideoCamera : SpeakerHigh} />
  );
}

export type MediaPlayerRowProps = {
  item: PlayerItem;
  state: PlayerState;
  /** Left out, there is one item only. Null: this is the last one. */
  onNext?: (() => void) | null;
  onPlay: () => void;
  onPause: () => void;
  /** A touch on the row: opens the sheet, or YouTube's player. */
  onOpen: () => void;
  disabled?: boolean;
  /**
   * `chat`: the card is this row. `card`: the row is a part of a card.
   * `outside`: the row stands on the other screens, on glass, and a touch goes
   * back to the card.
   */
  place: "chat" | "card" | "outside";
};

/** The closed player: its kind, the title, what it does and two buttons. */
export function MediaPlayerRow({
  item,
  state,
  onNext,
  onPlay,
  onPause,
  onOpen,
  disabled,
  place,
}: MediaPlayerRowProps) {
  const off = state.status === "waiting" || state.status === "unplayable";
  const playing = state.status === "playing";
  // As the button's own `disabled`. It still takes the pointer, so that a press
  // on it does not open the row.
  const offLook =
    "aria-disabled:cursor-default! aria-disabled:scale-[1]! aria-disabled:border-line! aria-disabled:bg-control! aria-disabled:text-text-3!";
  return (
    <Card
      inChat={place === "chat"}
      plain={place === "card"}
      className="w-full max-w-full!"
      leading={<KindIcon item={item} />}
      title={item.title}
      description={statusWords(state)}
      disabled={disabled}
      onClick={onOpen}
      aria-haspopup={place === "outside" ? undefined : "dialog"}
      end={
        // YouTube's player has its own controls: none of ours stand beside it.
        state.isYoutube ? undefined : (
          <RowEnd>
            {onNext !== undefined ? (
              <Button
                kind="quiet"
                size="small"
                iconOnly
                aria-label="Next"
                disabled={disabled}
                className={offLook}
                {...press(off, onNext)}
              >
                <SkipForward />
              </Button>
            ) : null}
            <Button
              kind="primary"
              size="small"
              iconOnly
              aria-label={playing ? "Pause" : "Play"}
              disabled={disabled}
              className={offLook}
              {...press(off, playing ? onPause : onPlay)}
            >
              {playing ? <Pause /> : <Play />}
            </Button>
          </RowEnd>
        )
      }
    />
  );
}

/** The title and the artist or channel, at the head of the sheet. */
function Head({ item }: { item: PlayerItem }) {
  return (
    <>
      <KindIcon item={item} />
      <span className="flex min-w-[0] flex-col">
        <span className="truncate">{item.title}</span>
        {item.artist_name ? (
          <span className="type-label truncate text-text-2">
            {item.artist_name}
          </span>
        ) : null}
      </span>
    </>
  );
}

// The ground of artwork that has no picture: the approved soft gradient.
const artGround =
  "text-[color-mix(in_srgb,var(--on-accent)_80%,transparent)] " +
  "[background:radial-gradient(70%_60%_at_25%_20%,color-mix(in_srgb,var(--on-accent)_28%,transparent),transparent_70%),linear-gradient(145deg,color-mix(in_srgb,var(--accent)_75%,var(--bg)),color-mix(in_srgb,var(--accent-2)_75%,var(--bg)))]";
const quietGround =
  "border border-solid border-line bg-control text-text-2 type-label";
const picture =
  "relative grid flex-none place-items-center overflow-hidden rounded-lg";
const squarePicture =
  "aspect-square w-[calc(var(--s-16)*2.5)] self-center in-[.compact]:w-[calc(var(--s-16)*2)]";
// YouTube asks for at least 200 by 200.
const widePicture =
  "aspect-video w-full min-w-[calc(var(--s-16)*3.125)] min-h-[calc(var(--s-16)*3.125)]";

/** One half of the picture: a touch skips, and a soft mark says so. */
function SkipHalf({
  back,
  disabled,
  onSkip,
}: {
  back?: boolean;
  disabled: boolean;
  onSkip: () => void;
}) {
  const [marks, setMarks] = useState(0);
  const [marked, setMarked] = useState(false);
  useEffect(() => {
    if (marks === 0) return;
    setMarked(true);
    const timer = setTimeout(() => setMarked(false), markMs);
    return () => clearTimeout(timer);
  }, [marks]);
  return (
    <button
      type="button"
      aria-label={`${back ? "Back" : "Forward"} ${skipSeconds} seconds`}
      {...press(disabled, () => {
        setMarks((count) => count + 1);
        onSkip();
      })}
      className={cx(
        "absolute inset-y-[0] z-[1] flex w-1/2 cursor-pointer items-center border-0 bg-transparent px-2 aria-disabled:cursor-default",
        // The ring stays inside the picture, which cuts off what is outside.
        "rounded-lg outline-solid outline-transparent outline-focus [outline-offset:calc(var(--focus-ring)*-1)] focus-visible:outline-accent",
        back ? "left-[0] justify-start" : "right-[0] justify-end",
      )}
    >
      <span
        aria-hidden="true"
        className={cx(
          "type-caption flex size-(--s-10) flex-col items-center justify-center rounded-full text-on-accent [&>svg]:size-4!",
          "bg-[color-mix(in_srgb,var(--text)_40%,transparent)] transition-opacity duration-base ease-standard",
          back && "[&>svg]:-scale-x-100",
          marked ? "opacity-100" : "opacity-0",
        )}
      >
        <ArrowRight />
        {skipSeconds} s
      </span>
    </button>
  );
}

/**
 * The time slider. It moves with the finger, and says where to go once it is
 * let go, so one drag is one seek.
 */
function TimeSlider({
  state,
  disabled,
  onSeek,
}: {
  state: PlayerState;
  disabled: boolean;
  onSeek: (positionSeconds: number) => void;
}) {
  const [dragged, setDragged] = useState<number>();
  // Each key press is a seek, and the player waits after it. Switched off then,
  // the slider would lose the focus and the next key.
  const [focused, setFocused] = useState(false);
  const off = state.status === "unplayable" || (disabled && !focused);
  const frame = useRef<HTMLDivElement>(null);
  const seek = useRef(onSeek);
  seek.current = onSeek;
  // The input's own `change` comes when it is let go, and for each key. React
  // gives only `input` under that name.
  useEffect(() => {
    const element = frame.current;
    if (!element) return;
    const letGo = (event: Event) => {
      seek.current(Number((event.target as HTMLInputElement).value));
      setDragged(undefined);
    };
    element.addEventListener("change", letGo);
    return () => element.removeEventListener("change", letGo);
  }, []);
  const length = Math.floor(state.durationSeconds ?? 0);
  const position = dragged ?? Math.floor(state.positionSeconds);
  return (
    <div ref={frame} className="flex flex-col">
      <Slider
        aria-label="Time"
        min={0}
        max={length}
        value={Math.min(position, length)}
        onValueChange={setDragged}
        format={(value) => `${clockTime(value)} of ${clockTime(length)}`}
        showValue={false}
        disabled={off || length === 0}
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
      />
      <div
        className={cx(
          "type-caption flex justify-between pt-1 tabular-nums",
          off ? "text-text-3" : "text-text-2",
        )}
      >
        <span>{clockTime(position)}</span>
        <span>{length > 0 ? `-${clockTime(length - position)}` : ""}</span>
      </div>
    </div>
  );
}

export type MediaPlayerSheetProps = {
  item: PlayerItem;
  state: PlayerState;
  /** From 0 to 1. */
  volume: number;
  /** Left out, there is nothing before it. */
  onPrevious?: () => void;
  onNext?: () => void;
  onPlay: () => void;
  onPause: () => void;
  onSeek: (positionSeconds: number) => void;
  onVolume: (volume: number) => void;
  onClose: () => void;
  /** YouTube's own player, with its own controls. Nothing of ours is over it. */
  youtubeFrame?: ReactNode;
};

/** The opened player. */
export function MediaPlayerSheet({
  item,
  state,
  volume,
  onPrevious,
  onNext,
  onPlay,
  onPause,
  onSeek,
  onVolume,
  onClose,
  youtubeFrame,
}: MediaPlayerSheetProps) {
  const [brokenCover, setBrokenCover] = useState<string>();
  const unplayable = state.status === "unplayable";
  const waiting = state.status === "waiting";
  const off = unplayable || waiting;
  const playing = state.status === "playing";
  const cover =
    state.coverAddress === brokenCover ? undefined : state.coverAddress;
  const shape = state.isYoutube ? widePicture : squarePicture;
  const skip = (seconds: number) => onSeek(state.positionSeconds + seconds);
  // As the round button's own `disabled`.
  const offLook = "aria-disabled:pointer-events-none aria-disabled:opacity-50";
  return (
    <Sheet title={<Head item={item} />} onClose={onClose}>
      {unplayable || state.couldNotPlay ? (
        <div role="status" className={cx(picture, shape, quietGround)}>
          <span className="px-4 text-center">
            {unplayable ? "This cannot be played here." : "Could not play"}
          </span>
        </div>
      ) : youtubeFrame ? (
        // The whole of YouTube's player shows: no border and no round corners
        // of ours cut into it.
        <div className={cx("flex-none", shape)}>{youtubeFrame}</div>
      ) : state.isYoutube ? (
        <div className={cx(picture, shape, quietGround)}>
          <Loader large />
        </div>
      ) : (
        <div className={cx(picture, shape, waiting ? quietGround : artGround)}>
          {waiting ? (
            <Loader large />
          ) : cover ? (
            <img
              src={cover}
              alt=""
              onError={() => setBrokenCover(cover)}
              className="size-full object-cover"
            />
          ) : (
            <SpeakerHigh className="size-(--s-12)!" aria-hidden="true" />
          )}
          <SkipHalf back disabled={off} onSkip={() => skip(-skipSeconds)} />
          <SkipHalf disabled={off} onSkip={() => skip(skipSeconds)} />
        </div>
      )}
      {state.isYoutube ? null : (
        <>
          <TimeSlider state={state} disabled={off} onSeek={onSeek} />
          <RoundButtonRow className="items-center!">
            <RoundButton
              size="small"
              aria-label="Previous"
              icon={<SkipBack />}
              className={offLook}
              {...press(off, onPrevious)}
            />
            <RoundButton
              kind="primary"
              size="large"
              aria-label={playing ? "Pause" : "Play"}
              icon={playing ? <Pause /> : <Play />}
              className={offLook}
              {...press(off, playing ? onPause : onPlay)}
            />
            <RoundButton
              size="small"
              aria-label="Next"
              icon={<SkipForward />}
              className={offLook}
              {...press(off, onNext)}
            />
          </RoundButtonRow>
          <Slider
            aria-label="Volume"
            value={Math.round(volume * 100)}
            onValueChange={(next) => onVolume(next / 100)}
            lowIcon={<SpeakerSlash />}
            highIcon={<SpeakerHigh />}
            showValue={false}
            disabled={unplayable}
          />
        </>
      )}
    </Sheet>
  );
}

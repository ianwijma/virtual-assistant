// A ringing alarm or timer: a card over the page, or the whole screen as over the
// lock screen of a phone.
import { Alarm, Timer } from "@heem/assets/icons";
import { Button, Icon, LargeCard } from "@heem/ui";
import { useId, useLayoutEffect, useRef } from "react";

const TOUCH_TO_HEAR = "Touch the screen to hear it";

export type RingingProps = {
  timerKind: "timer" | "alarm";
  /** What the person called it. May be empty. */
  label: string;
  /** The time of the alarm, or when the timer was due, such as "07:00". */
  time: string;
  /** Nothing is heard until somebody touches the screen. */
  needsTouch?: boolean;
  onStop: () => void;
  onSnooze: () => void;
};

const nameOf = ({
  label,
  timerKind,
}: Pick<RingingProps, "label" | "timerKind">) =>
  label || (timerKind === "alarm" ? "Alarm" : "Timer");

// The app around it can tell a touch on these from any other touch.
const answer = { "data-ring-answer": "" };

/** `isMissed`: nobody heard it, and there is nothing left to snooze. */
export function RingCard({
  isMissed,
  onStop,
  onSnooze,
  ...ring
}: RingingProps & { isMissed?: boolean }) {
  const { time, needsTouch, timerKind } = ring;
  const words = isMissed
    ? `Missed at ${time}`
    : needsTouch
      ? `${time} · ${TOUCH_TO_HEAR}`
      : time;
  return (
    // A solid ground under the glass: without it the page's words read through.
    <div role="alert" className="rounded-lg bg-glass-solid text-text">
      <LargeCard
        icon={<Icon icon={timerKind === "alarm" ? Alarm : Timer} />}
        title={nameOf(ring)}
      >
        <span className="type-body text-text-2">{words}</span>
        <div className="flex gap-2">
          {isMissed ? null : (
            <Button size="large" block onClick={onSnooze} {...answer}>
              Snooze
            </Button>
          )}
          <Button
            kind="primary"
            size="large"
            block
            onClick={onStop}
            {...answer}
          >
            Stop
          </Button>
        </div>
      </LargeCard>
    </div>
  );
}

// The ring is smaller in a low window, and the time goes with it.
const ringSize =
  "[--ring:min(calc(var(--s-16)*4),45dvh)] size-[var(--ring)] text-[calc(var(--ring)*.28)]";
const glow =
  "shadow-[0_0_0_var(--s-4)_color-mix(in_srgb,var(--accent)_13%,transparent),0_0_0_calc(var(--s-8)+var(--s-1))_color-mix(in_srgb,var(--accent)_7%,transparent)]";
const wideButton = "h-[var(--s-16)]! rounded-lg!";

/**
 * Covers everything until it is answered: nothing else closes it. It is always
 * dark, as on the phone. Focus goes to the screen itself, so that who is typing
 * stops nothing, and back to where it was afterwards.
 */
export function RingScreen({ onStop, onSnooze, ...ring }: RingingProps) {
  const { time, needsTouch } = ring;
  const nameId = useId();
  const timeId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const shown = dialog.current;
    if (!shown) return;
    shown.showModal();
    // The browser chose the first button.
    shown.focus();
    // Closed before it is taken away: only then the browser gives focus back.
    return () => shown.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      closedby="none"
      tabIndex={-1}
      aria-labelledby={`${nameId} ${timeId}`}
      // For a browser that does not know `closedby`.
      onCancel={(event) => event.preventDefault()}
      onKeyDown={(event) => {
        if (event.key === "Escape") event.preventDefault();
        // No key is for the page behind it.
        event.stopPropagation();
      }}
      className="dark m-[0px] outline-none flex h-dvh max-h-none w-screen max-w-none flex-col items-center overflow-y-auto overscroll-contain border-0 bg-bg pt-[calc(var(--s-5)+var(--safe-top,0px))] pr-[calc(var(--s-5)+var(--safe-right,0px))] pb-[calc(var(--s-5)+var(--safe-bottom,0px))] pl-[calc(var(--s-5)+var(--safe-left,0px))] text-text"
    >
      <div className="flex flex-1 items-center justify-center py-10">
        <div
          id={timeId}
          className={`flex items-center justify-center rounded-full border-[3px] border-solid border-accent font-bold tabular-nums leading-none ${ringSize} ${glow}`}
        >
          {time}
        </div>
      </div>
      <div className="mb-8 flex w-full flex-col items-center gap-2 text-center">
        <h1
          id={nameId}
          className="type-title m-[0px] line-clamp-2 max-w-full break-words"
        >
          {nameOf(ring)}
        </h1>
        {/* There from the start, so that a screen reader says the words. */}
        <p role="status" className="type-body m-[0px] min-h-6 text-text-2">
          {needsTouch ? TOUCH_TO_HEAR : null}
        </p>
      </div>
      <div className="flex w-full max-w-[calc(var(--s-16)*7.5)] flex-none gap-3">
        <Button
          size="large"
          block
          className={wideButton}
          onClick={onSnooze}
          {...answer}
        >
          Snooze
        </Button>
        <Button
          kind="primary"
          size="large"
          block
          className={wideButton}
          onClick={onStop}
          {...answer}
        >
          Stop
        </Button>
      </div>
    </dialog>
  );
}

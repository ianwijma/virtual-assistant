import type { HouseholdTimer } from "@heem/bridge";
import { Button, Sheet, SheetLayer } from "@heem/ui";
import { remainingLabel, remainingMs } from "./useRunningTimers";

const timerWords = { timer: "Timer", alarm: "Alarm", reminder: "Reminder" };

/** Why Pause, +1 minute and Cancel are dimmed: the page has no route to the core for them yet. */
export const timerSheetReason = "Not available on this device yet";

export type TimerSheetProps = {
  /** The timer the row came from; none closes the sheet. */
  timer: HouseholdTimer | undefined;
  /** The time now, ticking each second. */
  now: number;
  /** Esc, a touch outside the sheet and a swipe down. */
  onClose: () => void;
};

/**
 * The timer sheet over the launcher window, with the list dimmed behind it.
 * The buttons are dimmed: the page cannot yet reach the core's timer
 * changes (the server needs the record version only the core holds).
 */
export function TimerSheet({ timer, now, onClose }: TimerSheetProps) {
  const left = timer ? remainingMs(timer, now) : 0;
  const title = timer
    ? timer.timer.label || timerWords[timer.timer.kind]
    : "Timer";
  return (
    <SheetLayer open={timer !== undefined} onDismiss={onClose}>
      <Sheet
        label={title}
        title={title}
        actions={
          <>
            <Button disabled title={timerSheetReason}>
              Pause
            </Button>
            <Button disabled title={timerSheetReason}>
              +1 minute
            </Button>
            <Button disabled title={timerSheetReason}>
              Cancel
            </Button>
          </>
        }
      >
        <div className="type-heading text-text">
          {timer && timer.state !== "done" ? remainingLabel(left) : "Done"}
        </div>
        <div className="type-caption text-text-2">
          {timer?.state === "paused"
            ? "Paused"
            : timer?.state === "ringing"
              ? "Ringing"
              : "Running"}
        </div>
      </Sheet>
    </SheetLayer>
  );
}

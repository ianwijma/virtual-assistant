import { Alarm, Bell, Timer } from "@heem/assets/icons";
import type { TimerKind } from "@heem/bridge";
import { Button, Icon, Sheet, SheetLayer } from "@heem/ui";
import type { ReactNode } from "react";
import type { TimerRowData } from "../../layouts";

/** What a button of the timer sheet asks for. */
export type TimerSheetAction =
  | "pause"
  | "resume"
  | "extend"
  | "cancel"
  | "restart"
  | "stop"
  | "snooze"
  | "edit";

export type TimerSheetProps = {
  open: boolean;
  /** The timer to show. It stays while the sheet folds away. */
  row: TimerRowData | undefined;
  kind: TimerKind | undefined;
  onClose: () => void;
  onAction: (action: TimerSheetAction) => void;
};

const icons = { timer: Timer, alarm: Alarm, reminder: Bell };
const fallbackNames = {
  timer: "Timer",
  alarm: "Alarm",
  reminder: "Reminder",
};

/** The large number and the line under it. */
function wordsOf(row: TimerRowData, kind: TimerKind) {
  if (kind === "timer") {
    const line =
      row.state === "ringing"
        ? "Ringing"
        : row.state === "paused"
          ? "Paused"
          : row.state === "done"
            ? "Done"
            : `Ends at ${row.ends_at_text}`;
    return { number: row.time_text, line };
  }
  if (kind === "alarm") {
    return {
      number: row.time_text,
      line: row.state === "ringing" ? "Ringing" : row.repeat_text,
    };
  }
  return {
    number: row.time_text,
    line: row.state === "ringing" ? "Ringing" : row.when_text,
  };
}

/**
 * A timer, alarm or reminder lifted into its sheet: the name, where it rings,
 * the large number, when it ends, and its buttons. While it rings, Stop is
 * the one primary button.
 */
export function TimerSheet({
  open,
  row,
  kind,
  onClose,
  onAction,
}: TimerSheetProps) {
  const shown = row && kind ? { row, kind } : undefined;
  const words = shown ? wordsOf(shown.row, shown.kind) : undefined;
  const ringing = shown?.row.state === "ringing";
  const button = (
    action: TimerSheetAction,
    label: string,
    kindOfButton?: "primary" | "quiet",
  ): ReactNode => (
    <Button key={action} kind={kindOfButton} onClick={() => onAction(action)}>
      {label}
    </Button>
  );
  const actions: ReactNode[] = [];
  if (shown) {
    if (ringing) {
      actions.push(
        button("stop", "Stop", "primary"),
        button("snooze", "Snooze"),
      );
      if (shown.kind === "timer") {
        actions.push(button("restart", "Restart", "quiet"));
      }
    } else if (shown.kind === "timer") {
      const state = shown.row.state;
      actions.push(
        state === "paused"
          ? button("resume", "Resume")
          : state === "done"
            ? button("restart", "Restart")
            : button("pause", "Pause"),
      );
      if (state !== "done") actions.push(button("extend", "+1 minute"));
      actions.push(button("cancel", "Cancel", "quiet"));
    } else {
      actions.push(button("edit", "Edit"), button("cancel", "Cancel", "quiet"));
    }
  }
  return (
    <SheetLayer open={open && shown !== undefined} onDismiss={onClose}>
      <Sheet
        kind="card"
        title={
          shown ? (
            <>
              <Icon icon={icons[shown.kind]} />
              <span className="min-w-[0] flex-1 overflow-hidden text-ellipsis whitespace-nowrap">
                {shown.row.label || fallbackNames[shown.kind]}
              </span>
            </>
          ) : undefined
        }
        onClose={onClose}
        actions={actions}
      >
        {shown && words ? (
          <div className="flex flex-col gap-1">
            {shown.row.place ? (
              <p className="m-[0] type-body text-text-2">{shown.row.place}</p>
            ) : null}
            <div className="py-2 text-center type-display tabular-nums">
              {words.number}
            </div>
            {words.line ? (
              <p className="m-[0] text-center type-body text-text-2">
                {words.line}
              </p>
            ) : null}
          </div>
        ) : null}
      </Sheet>
    </SheetLayer>
  );
}

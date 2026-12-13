import {
  Alarm,
  ListChecks,
  Lock,
  PencilSimple,
  Timer,
} from "@heem/assets/icons";
import { Card, LargeCard } from "../composed/frames/card/Card";
import { Button } from "../core/button/Button";
import { Checkbox } from "../core/checkbox/Checkbox";
import { Icon } from "../core/icon/Icon";
import { RowEnd } from "../core/row/Row";
import { Toggle } from "../core/toggle/Toggle";

// The views below are plain: they take resolved values. The catalog binds
// them to the A2UI data model (see `catalog.tsx`).

export type TimerStateWord = "running" | "paused" | "ringing" | "done";

export type RingingButtonsProps = {
  onStop?: () => void;
  onSnooze?: () => void;
};

// While something rings, Stop is the one primary button.
function RingingButtons({ onStop, onSnooze }: RingingButtonsProps) {
  return (
    <>
      <Button kind="primary" size="small" onClick={onStop}>
        Stop
      </Button>
      <Button size="small" onClick={onSnooze}>
        Snooze
      </Button>
    </>
  );
}

/**
 * What a timer card can do besides Stop and Snooze. The protocol has no
 * message for these yet, so a button without its handler is drawn off.
 */
export type TimerControlsProps = {
  onPause?: () => void;
  onResume?: () => void;
  onAddTime?: () => void;
  onCancel?: () => void;
  onRestart?: () => void;
};

export type TimerCardViewProps = RingingButtonsProps &
  TimerControlsProps & {
    label: string;
    /** The time that is left, such as "04:32". */
    timeText: string;
    /** When it rings, such as "18:40". Shown while it runs. */
    endsAtText?: string;
    /** Where it rings, such as "Kitchen tablet". */
    place?: string;
    state: TimerStateWord;
    /** The large form: the time as a big number, with its buttons. */
    open?: boolean;
  };

function secondLine(
  state: TimerStateWord,
  place?: string,
  endsAtText?: string,
) {
  const word = {
    running: endsAtText ? `Ends at ${endsAtText}` : "",
    paused: "Paused",
    ringing: "Ringing",
    done: "Done",
  }[state];
  return [word, place].filter(Boolean).join(" · ");
}

/** A timer: its row, or opened large with its time and buttons. */
export function TimerCardView({
  label,
  timeText,
  endsAtText,
  place,
  state,
  open,
  onStop,
  onSnooze,
  onPause,
  onResume,
  onAddTime,
  onCancel,
  onRestart,
}: TimerCardViewProps) {
  const ringing = state === "ringing";
  const paused = state === "paused";
  if (open) {
    return (
      <LargeCard
        icon={<Icon icon={Timer} />}
        title={label || "Timer"}
        time={paused ? "paused" : undefined}
        number={timeText}
        fresh
      >
        <div className="grid grid-cols-3 gap-2">
          {ringing ? (
            <Button kind="primary" onClick={onStop}>
              Stop
            </Button>
          ) : paused ? (
            <Button disabled={!onResume} onClick={onResume}>
              Resume
            </Button>
          ) : (
            <Button disabled={!onPause} onClick={onPause}>
              Pause
            </Button>
          )}
          <Button disabled={!onAddTime} onClick={onAddTime}>
            +1 minute
          </Button>
          {ringing ? (
            <Button kind="quiet" disabled={!onRestart} onClick={onRestart}>
              Restart
            </Button>
          ) : (
            <Button kind="quiet" disabled={!onCancel} onClick={onCancel}>
              Cancel
            </Button>
          )}
        </div>
      </LargeCard>
    );
  }
  return (
    <Card
      leading={<Icon icon={Timer} />}
      title={label || "Timer"}
      description={secondLine(state, place, endsAtText)}
      end={
        <RowEnd>
          {ringing ? (
            <RingingButtons onStop={onStop} onSnooze={onSnooze} />
          ) : state === "done" ? null : paused ? (
            <Button size="small" disabled={!onResume} onClick={onResume}>
              Resume
            </Button>
          ) : (
            <Button size="small" disabled={!onPause} onClick={onPause}>
              Pause
            </Button>
          )}
        </RowEnd>
      }
    />
  );
}

export type AlarmCardViewProps = RingingButtonsProps & {
  label: string;
  /** When it rings, such as "07:30". */
  timeText: string;
  /** The days it repeats on, such as "Every weekday". */
  repeatText?: string;
  place?: string;
  /** An alarm that is off is dimmed. */
  enabled: boolean;
  ringing: boolean;
};

/** An alarm in its row form. */
export function AlarmCardView({
  label,
  timeText,
  repeatText,
  place,
  enabled,
  ringing,
  onStop,
  onSnooze,
}: AlarmCardViewProps) {
  const line = ringing
    ? secondLine("ringing", place)
    : [timeText, repeatText, place].filter(Boolean).join(" · ");
  return (
    <Card
      leading={<Icon icon={Alarm} />}
      title={label || "Alarm"}
      description={line}
      dimmed={!enabled && !ringing}
      end={
        <RowEnd>
          {ringing ? (
            <RingingButtons onStop={onStop} onSnooze={onSnooze} />
          ) : (
            <Toggle checked={enabled} aria-label="On" />
          )}
        </RowEnd>
      }
    />
  );
}

export type ChecklistItem = { text: string; done?: boolean };

export type ChecklistViewProps = {
  title: string;
  /** For example "3 left of 8". */
  summary?: string;
  /** When it last changed, such as "now": at the end of the opened head. */
  changed?: string;
  isPrivate?: boolean;
  items?: readonly ChecklistItem[];
  /** The opened form: the items, open ones first and ticked ones after them. */
  open?: boolean;
};

/** A checklist: its row, or opened with its items. */
export function ChecklistView({
  title,
  summary,
  changed,
  isPrivate,
  items = [],
  open,
}: ChecklistViewProps) {
  if (open) {
    const ordered = [
      ...items.filter((item) => !item.done),
      ...items.filter((item) => item.done),
    ];
    return (
      <LargeCard
        plain
        icon={<Icon icon={ListChecks} />}
        title={title}
        time={changed}
      >
        <div className="flex flex-col">
          {ordered.map((item, index) => (
            <Checkbox
              key={index}
              className="min-h-(--s-8)!"
              checked={Boolean(item.done)}
              readOnly
            >
              {item.text}
            </Checkbox>
          ))}
        </div>
      </LargeCard>
    );
  }
  return (
    <Card
      leading={<Icon icon={ListChecks} />}
      title={title}
      description={summary}
      end={
        isPrivate ? (
          <RowEnd>
            <Icon icon={Lock} small label="Private" />
          </RowEnd>
        ) : undefined
      }
    />
  );
}

export type NoteViewProps = {
  title: string;
  /** The first words of the note. */
  text?: string;
  /** Who changed it and when, such as "Sam, 2 h ago". */
  changed?: string;
};

/** A note in its compact row: the pen, the title, who changed it and when. */
export function NoteView({ title, text, changed }: NoteViewProps) {
  return (
    <Card
      leading={<Icon icon={PencilSimple} />}
      title={title}
      description={changed || text}
    />
  );
}

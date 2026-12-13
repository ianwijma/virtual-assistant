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
import { RowEnd, RowNumber, RowTime } from "../core/row/Row";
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

export type TimerCardViewProps = RingingButtonsProps & {
  label: string;
  /** The time that is left, such as "04:32". */
  timeText: string;
  /** Where it rings, such as "Kitchen tablet". */
  place?: string;
  state: TimerStateWord;
};

const stateWords: Record<TimerStateWord, string> = {
  running: "",
  paused: "Paused",
  ringing: "Ringing",
  done: "Done",
};

function secondLine(state: TimerStateWord, place?: string) {
  return [stateWords[state], place].filter(Boolean).join(" · ");
}

/** A timer in its row form. */
export function TimerCardView({
  label,
  timeText,
  place,
  state,
  onStop,
  onSnooze,
}: TimerCardViewProps) {
  const ringing = state === "ringing";
  return (
    <Card
      leading={<Icon icon={Timer} tone={ringing ? "accent" : undefined} />}
      title={label || "Timer"}
      description={secondLine(state, place)}
      fresh={ringing}
      end={
        <RowEnd>
          {ringing ? (
            <RingingButtons onStop={onStop} onSnooze={onSnooze} />
          ) : (
            <RowNumber>{timeText}</RowNumber>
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
  place?: string;
  /** An alarm that is off is dimmed. */
  enabled: boolean;
  ringing: boolean;
};

/** An alarm in its row form. */
export function AlarmCardView({
  label,
  timeText,
  place,
  enabled,
  ringing,
  onStop,
  onSnooze,
}: AlarmCardViewProps) {
  const line = ringing
    ? secondLine("ringing", place)
    : [timeText, place].filter(Boolean).join(" · ");
  return (
    <Card
      leading={<Icon icon={Alarm} tone={ringing ? "accent" : undefined} />}
      title={label || "Alarm"}
      description={enabled || ringing ? line : `Off · ${line}`}
      dimmed={!enabled && !ringing}
      fresh={ringing}
      end={
        <RowEnd>
          {ringing ? (
            <RingingButtons onStop={onStop} onSnooze={onSnooze} />
          ) : (
            <>
              <RowTime>{timeText}</RowTime>
              <Toggle checked={enabled} aria-label="On" />
            </>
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
  isPrivate?: boolean;
  items?: readonly ChecklistItem[];
  /** The opened form: the items, open ones first and ticked ones after them. */
  open?: boolean;
};

/** A checklist: its row, or opened with its items. */
export function ChecklistView({
  title,
  summary,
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
      <LargeCard icon={<Icon icon={ListChecks} />} title={title} time={summary}>
        <div className="flex flex-col">
          {ordered.map((item, index) => (
            <Checkbox key={index} checked={Boolean(item.done)} readOnly>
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

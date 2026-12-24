import {
  Alarm,
  Bell,
  Devices,
  ListChecks,
  Lock,
  PencilSimple,
  Plus,
  Timer,
} from "@heem/assets/icons";
import { type KeyboardEvent, useState } from "react";
import { WaitingToSendMark } from "../composed/conversation/quiet-states/QuietStates";
import { Card, LargeCard } from "../composed/frames/card/Card";
import { Avatar } from "../core/avatar/Avatar";
import { Button } from "../core/button/Button";
import { Checkbox } from "../core/checkbox/Checkbox";
import { Field } from "../core/field/Field";
import { Icon } from "../core/icon/Icon";
import { List, RowEnd, RowTime } from "../core/row/Row";
import { cx } from "../core/shared/hooks";
import { Glass } from "../core/surface/Surface";
import { Toggle } from "../core/toggle/Toggle";
import { useHold } from "./hold";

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
 * What a timer card can do besides Stop and Snooze. A button without its
 * handler is drawn off.
 */
export type TimerControlsProps = {
  /** A touch on the row: opens the timer as a sheet. */
  onOpen?: () => void;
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
    /** Inside a surface that has its own ground, such as a composed card. */
    plain?: boolean;
    /** The row's change waits to be sent: the second line is the mark. */
    waiting?: boolean;
  };

function secondLine(
  state: TimerStateWord,
  place?: string,
  endsAtText?: string,
) {
  const word = {
    running: endsAtText ?? "",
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
  plain,
  waiting,
  onStop,
  onSnooze,
  onOpen,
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
      plain={plain}
      waiting={waiting}
      leading={<Icon icon={Timer} />}
      title={label || "Timer"}
      description={secondLine(state, place, endsAtText)}
      onClick={onOpen}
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
  /** A touch on the row: opens the alarm as a sheet. */
  onOpen?: () => void;
  label: string;
  /** When it rings, such as "07:30". */
  timeText: string;
  /** The days it repeats on, such as "Every weekday". */
  repeatText?: string;
  place?: string;
  /** An alarm that is off is dimmed. */
  enabled: boolean;
  ringing: boolean;
  /** The toggle was touched: switch the alarm on or off. */
  onToggle?: () => void;
  plain?: boolean;
  /** The row's change waits to be sent: the second line is the mark. */
  waiting?: boolean;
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
  onOpen,
  onToggle,
  plain,
  waiting,
}: AlarmCardViewProps) {
  const line = ringing
    ? secondLine("ringing", place)
    : [timeText, repeatText, place].filter(Boolean).join(" · ");
  return (
    <Card
      plain={plain}
      waiting={waiting}
      leading={<Icon icon={Alarm} />}
      title={label || "Alarm"}
      description={line}
      dimmed={!enabled && !ringing}
      onClick={onOpen}
      end={
        <RowEnd>
          {ringing ? (
            <RingingButtons onStop={onStop} onSnooze={onSnooze} />
          ) : (
            <Toggle
              checked={enabled}
              aria-label="On"
              disabled={!onToggle}
              onCheckedChange={() => onToggle?.()}
            />
          )}
        </RowEnd>
      }
    />
  );
}

/** A reminder in its row: the bell, what to do, the day, and the time at the end. */
export type ReminderCardViewProps = RingingButtonsProps & {
  label: string;
  /** The day, such as "Today" or "Tomorrow", and how it repeats. */
  whenText?: string;
  /** The time it rings, such as "20:00". */
  timeText?: string;
  state: TimerStateWord;
  /** A touch on the row: opens the reminder as a sheet. */
  onOpen?: () => void;
  plain?: boolean;
  /** The row's change waits to be sent: the second line is the mark. */
  waiting?: boolean;
};

export function ReminderCardView({
  label,
  whenText,
  timeText,
  state,
  onStop,
  onSnooze,
  onOpen,
  plain,
  waiting,
}: ReminderCardViewProps) {
  const ringing = state === "ringing";
  return (
    <Card
      plain={plain}
      waiting={waiting}
      leading={<Icon icon={Bell} />}
      title={label || "Reminder"}
      description={ringing ? "Ringing" : state === "done" ? "Done" : whenText}
      dimmed={state === "done"}
      onClick={onOpen}
      end={
        <RowEnd>
          {ringing ? (
            <RingingButtons onStop={onStop} onSnooze={onSnooze} />
          ) : timeText ? (
            <RowTime>{timeText}</RowTime>
          ) : null}
        </RowEnd>
      }
    />
  );
}

/** The person who added a line, shown as an avatar at its end. */
export type ChecklistItemPerson = {
  name: string;
  /** The class of their accent, such as `accent-tide`. */
  accentClass?: string;
  /** The address of their photo, when they have one. */
  photo?: string;
};

export type ChecklistItem = {
  /** The id the actions name. Without one, the line cannot be changed. */
  item_id?: string;
  text: string;
  done?: boolean;
  /** Who added the line, when known. */
  added_by?: ChecklistItemPerson;
  /** The line's change waits to be sent: the mark is its second line. */
  waiting?: boolean;
};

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
  /** The opened form without its head: only the lines, for a screen that has its own top bar. */
  bare?: boolean;
  /** A tick or an untick. Without it the ticks are read only. */
  onToggle?: (itemId: string) => void;
  /** The words of a line were changed in place. */
  onEditItem?: (itemId: string, text: string) => void;
  /** A new line was typed at the end: shows the "Add an item" line. */
  onAddItem?: (text: string) => void;
  /** A hold on a line. */
  onHoldItem?: (itemId: string) => void;
  /** A touch on the row: opens the checklist as a sheet. */
  onOpen?: () => void;
  plain?: boolean;
};

type ChecklistLineProps = {
  item: ChecklistItem;
  onToggle?: (itemId: string) => void;
  onEditItem?: (itemId: string, text: string) => void;
  onHoldItem?: (itemId: string) => void;
};

const lineClasses = "flex items-center gap-1 px-pad min-h-(--s-8)";

// One line: the tick, and the words. A touch on the words edits them in place.
function ChecklistLine({
  item,
  onToggle,
  onEditItem,
  onHoldItem,
}: ChecklistLineProps) {
  const id = item.item_id;
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(item.text);
  const hold = useHold(id && onHoldItem ? () => onHoldItem(id) : undefined);
  const done = Boolean(item.done);
  const finish = (save: boolean) => {
    setEditing(false);
    const text = draft.trim();
    if (save && id && text && text !== item.text) onEditItem?.(id, text);
  };
  return (
    <div className={lineClasses} data-item-id={id} {...hold.props}>
      <Checkbox
        aria-label={item.text}
        checked={done}
        {...(id && onToggle
          ? { onChange: () => onToggle(id) }
          : { readOnly: true, onChange: () => {} })}
      />
      <div className="flex min-w-[0] flex-1 flex-col">
        {editing ? (
          <Field
            size="small"
            className="w-full min-w-[0]"
            aria-label="Item text"
            autoFocus
            value={draft}
            onValueChange={setDraft}
            onBlur={() => finish(true)}
            onKeyDown={(event: KeyboardEvent) => {
              if (event.key === "Enter") finish(true);
              if (event.key === "Escape") {
                // The key is the field's: a sheet around it stays open.
                event.stopPropagation();
                finish(false);
              }
            }}
          />
        ) : (
          <button
            type="button"
            disabled={!id || !onEditItem}
            className={cx(
              "type-body min-h-control w-full min-w-[0] cursor-pointer overflow-hidden text-left text-ellipsis whitespace-nowrap",
              "disabled:cursor-default",
              done ? "text-text-3 line-through" : "text-text",
            )}
            onClick={() => {
              if (hold.wasHeld()) return;
              setDraft(item.text);
              setEditing(true);
            }}
          >
            {item.text}
          </button>
        )}
        {item.waiting ? (
          <WaitingToSendMark className="type-label pb-1 text-text-2" />
        ) : null}
      </div>
      {item.added_by ? (
        <Avatar
          size={24}
          name={item.added_by.name}
          photo={item.added_by.photo}
          className={cx("flex-none", item.added_by.accentClass)}
        >
          {item.added_by.name.trim().charAt(0).toUpperCase()}
        </Avatar>
      ) : null}
    </div>
  );
}

// The "Add an item" line: a plain row with a plus. A touch turns it into a
// field in place. Enter adds the line and keeps the field for the next one;
// Esc, or leaving the field empty, puts the plain row back.
function AddItemLine({ onAddItem }: { onAddItem: (text: string) => void }) {
  const [adding, setAdding] = useState(false);
  const [draft, setDraft] = useState("");
  const finish = (save: boolean) => {
    const text = draft.trim();
    if (save && text) onAddItem(text);
    setDraft("");
    setAdding(false);
  };
  if (!adding) {
    return (
      <button
        type="button"
        className={cx(
          lineClasses,
          "type-body w-full cursor-pointer gap-3 border-0 bg-transparent text-left text-text hover:bg-control-hover",
        )}
        onClick={() => setAdding(true)}
      >
        <span className="flex size-6 flex-none items-center justify-center">
          <Icon icon={Plus} />
        </span>
        Add an item
      </button>
    );
  }
  return (
    <div className={cx(lineClasses, "gap-3")}>
      <span className="flex size-6 flex-none items-center justify-center">
        <Icon icon={Plus} />
      </span>
      <Field
        size="small"
        className="min-w-[0] flex-1"
        aria-label="Add an item"
        autoFocus
        value={draft}
        onValueChange={setDraft}
        onBlur={() => finish(true)}
        onKeyDown={(event: KeyboardEvent) => {
          if (event.key === "Escape") {
            event.stopPropagation();
            finish(false);
          }
          if (event.key !== "Enter") return;
          const text = draft.trim();
          if (!text) return;
          onAddItem(text);
          setDraft("");
        }}
      />
    </div>
  );
}

/** A checklist: its row, or opened with its items. */
export function ChecklistView({
  title,
  summary,
  changed,
  isPrivate,
  items = [],
  open,
  bare,
  onToggle,
  onEditItem,
  onAddItem,
  onHoldItem,
  onOpen,
  plain,
}: ChecklistViewProps) {
  if (open || bare) {
    const ordered = [
      ...items.filter((item) => !item.done),
      ...items.filter((item) => item.done),
    ];
    const lines = (
      <>
        {ordered.map((item, index) => (
          <ChecklistLine
            key={item.item_id ?? index}
            item={item}
            onToggle={onToggle}
            onEditItem={onEditItem}
            onHoldItem={onHoldItem}
          />
        ))}
        {ordered.length === 0 ? (
          <p className="m-[0] type-body p-3 text-text-2">
            Nothing on this list yet.
          </p>
        ) : null}
        {onAddItem ? <AddItemLine onAddItem={onAddItem} /> : null}
      </>
    );
    if (bare) {
      return (
        <Glass className="overflow-hidden rounded-lg">
          <List kind="plain">{lines}</List>
        </Glass>
      );
    }
    return (
      <LargeCard
        plain
        icon={<Icon icon={ListChecks} />}
        title={title}
        time={changed}
      >
        <div className="flex flex-col">{lines}</div>
      </LargeCard>
    );
  }
  return (
    <Card
      plain={plain}
      leading={<Icon icon={ListChecks} />}
      title={title}
      description={summary}
      onClick={onOpen}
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
  /** The opened form: the whole text on glass, with who changed it under it. */
  open?: boolean;
  /**
   * The opened form inside a sheet: one plain block with a rule between the
   * lines, and the avatar of `changedBy` before who changed it.
   */
  inSheet?: boolean;
  changedBy?: ChecklistItemPerson;
  /** A touch on the row: opens the note as a sheet. */
  onOpen?: () => void;
  /** The row's two small buttons, when given. */
  onEdit?: () => void;
  onSend?: () => void;
  plain?: boolean;
};

/** A note: its compact row (the pen, the title, who changed it and when), or opened. */
export function NoteView({
  title,
  text,
  changed,
  open,
  inSheet,
  changedBy,
  onOpen,
  onEdit,
  onSend,
  plain,
}: NoteViewProps) {
  if (inSheet) {
    return (
      <div className="flex flex-col gap-3 rounded-md border border-solid border-line bg-surface p-4">
        {text ? (
          <ul className="m-[0] flex list-none flex-col p-[0]">
            {text.split("\n").map((line, index) => (
              <li
                key={index}
                className="type-body border-0 border-b border-solid border-line py-2 text-text [overflow-wrap:anywhere] last:border-b-0"
              >
                {line}
              </li>
            ))}
          </ul>
        ) : (
          <p className="type-body m-[0] text-text-2">Nothing written yet.</p>
        )}
        {changed ? (
          <span className="flex items-center gap-2 type-label text-text-2">
            {changedBy ? (
              <Avatar
                size={24}
                name={changedBy.name}
                photo={changedBy.photo}
                className={cx("flex-none", changedBy.accentClass)}
              >
                {changedBy.name.trim().charAt(0).toUpperCase()}
              </Avatar>
            ) : null}
            {changed}
          </span>
        ) : null}
      </div>
    );
  }
  if (open) {
    return (
      <Glass className="flex flex-col gap-2 rounded-lg p-4">
        {text ? (
          <div className="flex flex-col gap-3">
            {text.split("\n").map((paragraph, index) => (
              <p key={index} className="type-body m-[0] text-text">
                {paragraph}
              </p>
            ))}
          </div>
        ) : (
          <p className="type-body m-[0] text-text-3">Nothing written yet.</p>
        )}
        {changed ? (
          <span className="type-label text-text-2">{changed}</span>
        ) : null}
      </Glass>
    );
  }
  return (
    <Card
      plain={plain}
      leading={<Icon icon={PencilSimple} />}
      title={title}
      description={changed || text}
      onClick={onOpen}
      end={
        onEdit || onSend ? (
          <RowEnd>
            {onEdit ? (
              <Button size="small" iconOnly aria-label="Edit" onClick={onEdit}>
                <Icon icon={PencilSimple} />
              </Button>
            ) : null}
            {onSend ? (
              <Button
                size="small"
                iconOnly
                aria-label="Send to a device"
                onClick={onSend}
              >
                <Icon icon={Devices} />
              </Button>
            ) : null}
          </RowEnd>
        ) : undefined
      }
    />
  );
}

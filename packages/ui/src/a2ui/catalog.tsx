import { createComponentImplementation } from "@a2ui/react";
import { Catalog } from "@a2ui/web_core";
import { CommonSchemas } from "@a2ui/web_core/v1_0";
import type { ReactNode } from "react";
import { z } from "zod";
import {
  AlarmCardView,
  type ChecklistItem,
  ChecklistView,
  NoteView,
  ReminderCardView,
  TimerCardView,
  type TimerStateWord,
} from "./cards";
import {
  type ListGroupPerson,
  type ListGroupRow,
  ListGroupView,
  NewRowView,
} from "./ListGroup";
import { VeryLongListView } from "./VeryLongList";

/**
 * The id of our catalog, and the version of all a device can draw. A layout
 * names the version it needs. Version 2 adds the cards an assistant composes.
 */
export const heemCatalogId = "heem.local:catalog/1";
export const heemCatalogVersion = 2;

const { DynamicString, DynamicBoolean, DynamicValue, Action } = CommonSchemas;

const timerStates = new Set<string>(["running", "paused", "ringing", "done"]);

function timerState(value: string | undefined): TimerStateWord {
  return value && timerStates.has(value)
    ? (value as TimerStateWord)
    : "running";
}

function asArray<T>(value: unknown): T[] {
  return Array.isArray(value) ? (value as T[]) : [];
}

/** What a bound action is called with: it may add values to its context. */
type BoundAction = (options?: {
  metadata?: { extensions?: Record<string, unknown> };
}) => Promise<void>;

/**
 * Fires an action and adds values to its context. They are not in the layout:
 * the view knows them, such as the id of the line that was touched. The screen
 * puts them in the context next to the layout's own.
 */
function fireWith(
  action: BoundAction | undefined,
  extra: Record<string, unknown>,
) {
  void action?.({ metadata: { extensions: extra } });
}

// The layout puts the timer id in the context of each timer action:
// `timer.stop`, `timer.snooze`, `timer.pause`, `timer.resume`,
// `timer.add_time`, `timer.cancel`, `timer.restart` and `timer.open`. A button
// without its action is drawn off.
const TimerCardApi = {
  name: "TimerCard",
  schema: z.object({
    label: DynamicString.optional(),
    timeText: DynamicString.optional(),
    endsAtText: DynamicString.optional(),
    place: DynamicString.optional(),
    state: DynamicString.optional(),
    open: DynamicBoolean.optional(),
    onStop: Action.optional(),
    onSnooze: Action.optional(),
    onOpen: Action.optional(),
    onPause: Action.optional(),
    onResume: Action.optional(),
    onAddTime: Action.optional(),
    onCancel: Action.optional(),
    onRestart: Action.optional(),
    waiting: DynamicBoolean.optional(),
  }),
};

const AlarmCardApi = {
  name: "AlarmCard",
  schema: z.object({
    label: DynamicString.optional(),
    timeText: DynamicString.optional(),
    repeatText: DynamicString.optional(),
    place: DynamicString.optional(),
    enabled: DynamicBoolean.optional(),
    state: DynamicString.optional(),
    onStop: Action.optional(),
    onSnooze: Action.optional(),
    onOpen: Action.optional(),
    onToggle: Action.optional(),
    waiting: DynamicBoolean.optional(),
  }),
};

// A reminder: a bell, what to do, the day and the time.
const ReminderCardApi = {
  name: "ReminderCard",
  schema: z.object({
    label: DynamicString.optional(),
    whenText: DynamicString.optional(),
    timeText: DynamicString.optional(),
    state: DynamicString.optional(),
    onStop: Action.optional(),
    onSnooze: Action.optional(),
    onOpen: Action.optional(),
    waiting: DynamicBoolean.optional(),
  }),
};

// The item actions add the touched item to the context: `item_id`, and for
// an edit or an add also `text`.
const ChecklistApi = {
  name: "Checklist",
  schema: z.object({
    title: DynamicString,
    summary: DynamicString.optional(),
    changed: DynamicString.optional(),
    isPrivate: DynamicBoolean.optional(),
    open: DynamicBoolean.optional(),
    bare: DynamicBoolean.optional(),
    items: DynamicValue.optional(),
    onToggle: Action.optional(),
    onEditItem: Action.optional(),
    onAddItem: Action.optional(),
    onHoldItem: Action.optional(),
  }),
};

// A row action adds the touched list to the context: `list_id`.
const ListGroupApi = {
  name: "ListGroup",
  schema: z.object({
    heading: DynamicString,
    // The rows and the people live in the data model.
    rows: DynamicValue,
    people: DynamicValue.optional(),
    onOpen: Action.optional(),
    onHold: Action.optional(),
  }),
};

// The "+ New list" row. Without its action it is not drawn.
const NewRowApi = {
  name: "NewRow",
  schema: z.object({
    label: DynamicString,
    onPress: Action.optional(),
  }),
};

const NoteApi = {
  name: "Note",
  schema: z.object({
    title: DynamicString,
    text: DynamicString.optional(),
    changed: DynamicString.optional(),
    open: DynamicBoolean.optional(),
  }),
};

const VeryLongListApi = {
  name: "VeryLongList",
  schema: z.object({
    // The rows live in the data model: `{ "path": "/lists/long/rows" }`.
    rows: DynamicValue,
    height: z.number().optional(),
  }),
};

/** Marks the root of one of our components, so the outcome check can find it. */
export const heemContentAttribute = "data-heem-content";

function Marked({ children }: { children: ReactNode }) {
  return (
    <div className="contents" {...{ [heemContentAttribute]: "" }}>
      {children}
    </div>
  );
}

const TimerCard = createComponentImplementation(TimerCardApi, ({ props }) => (
  <Marked>
    <TimerCardView
      label={props.label ?? ""}
      timeText={props.timeText ?? ""}
      endsAtText={props.endsAtText || undefined}
      place={props.place}
      state={timerState(props.state)}
      open={props.open}
      onStop={props.onStop}
      onSnooze={props.onSnooze}
      onOpen={props.onOpen}
      onPause={props.onPause}
      onResume={props.onResume}
      onAddTime={props.onAddTime}
      onCancel={props.onCancel}
      onRestart={props.onRestart}
      waiting={props.waiting}
    />
  </Marked>
));

const AlarmCard = createComponentImplementation(AlarmCardApi, ({ props }) => (
  <Marked>
    <AlarmCardView
      label={props.label ?? ""}
      timeText={props.timeText ?? ""}
      repeatText={props.repeatText || undefined}
      place={props.place}
      enabled={props.enabled ?? true}
      ringing={props.state === "ringing"}
      onStop={props.onStop}
      onSnooze={props.onSnooze}
      onOpen={props.onOpen}
      onToggle={props.onToggle}
      waiting={props.waiting}
    />
  </Marked>
));

const ReminderCard = createComponentImplementation(
  ReminderCardApi,
  ({ props }) => (
    <Marked>
      <ReminderCardView
        label={props.label ?? ""}
        whenText={props.whenText || undefined}
        timeText={props.timeText || undefined}
        state={timerState(props.state)}
        onStop={props.onStop}
        onSnooze={props.onSnooze}
        onOpen={props.onOpen}
        waiting={props.waiting}
      />
    </Marked>
  ),
);

const Checklist = createComponentImplementation(ChecklistApi, ({ props }) => (
  <Marked>
    <ChecklistView
      title={props.title}
      summary={props.summary}
      changed={props.changed}
      isPrivate={props.isPrivate}
      open={props.open}
      bare={props.bare}
      items={asArray<ChecklistItem>(props.items)}
      onToggle={
        props.onToggle
          ? (itemId) => fireWith(props.onToggle, { item_id: itemId })
          : undefined
      }
      onEditItem={
        props.onEditItem
          ? (itemId, text) =>
              fireWith(props.onEditItem, { item_id: itemId, text })
          : undefined
      }
      onAddItem={
        props.onAddItem
          ? (text) => fireWith(props.onAddItem, { text })
          : undefined
      }
      onHoldItem={
        props.onHoldItem
          ? (itemId) => fireWith(props.onHoldItem, { item_id: itemId })
          : undefined
      }
    />
  </Marked>
));

const Note = createComponentImplementation(NoteApi, ({ props }) => (
  <Marked>
    <NoteView
      title={props.title}
      text={props.text}
      changed={props.changed}
      open={props.open}
    />
  </Marked>
));

const ListGroup = createComponentImplementation(ListGroupApi, ({ props }) => (
  <Marked>
    <ListGroupView
      heading={props.heading}
      rows={asArray<ListGroupRow>(props.rows)}
      people={asArray<ListGroupPerson>(props.people)}
      onOpen={
        props.onOpen
          ? (listId) => fireWith(props.onOpen, { list_id: listId })
          : undefined
      }
      onHold={
        props.onHold
          ? (listId) => fireWith(props.onHold, { list_id: listId })
          : undefined
      }
    />
  </Marked>
));

const NewRow = createComponentImplementation(NewRowApi, ({ props }) => (
  <Marked>
    <NewRowView
      label={props.label}
      onPress={props.onPress ? () => fireWith(props.onPress, {}) : undefined}
    />
  </Marked>
));

const VeryLongList = createComponentImplementation(
  VeryLongListApi,
  ({ props }) => (
    <Marked>
      <VeryLongListView
        rows={asArray<{ title: string; description?: string }>(props.rows)}
        height={props.height}
      />
    </Marked>
  ),
);

/** Our catalog, version 1: the components a bundled or server layout may use. */
export const heemCatalog = new Catalog(
  heemCatalogId,
  "1.0", // The A2UI protocol version it targets.
  [
    TimerCard,
    AlarmCard,
    ReminderCard,
    Checklist,
    Note,
    ListGroup,
    NewRow,
    VeryLongList,
  ],
  [],
);

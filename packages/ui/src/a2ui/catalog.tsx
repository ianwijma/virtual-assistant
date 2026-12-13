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
  TimerCardView,
  type TimerStateWord,
} from "./cards";
import {
  type ListGroupPerson,
  type ListGroupRow,
  ListGroupView,
} from "./ListGroup";
import { VeryLongListView } from "./VeryLongList";

/** The id of our catalog, and its version. A layout names the version it needs. */
export const heemCatalogId = "heem.local:catalog/1";
export const heemCatalogVersion = 1;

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

// The ringing buttons fire `timer.stop` and `timer.snooze`. The layout puts the
// timer id in the action's context.
// Pause, resume, +1 minute, cancel and restart have no message in the protocol
// yet: a layout may bind them, and a button without its action is drawn off.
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
    onPause: Action.optional(),
    onResume: Action.optional(),
    onAddTime: Action.optional(),
    onCancel: Action.optional(),
    onRestart: Action.optional(),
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
  }),
};

const ChecklistApi = {
  name: "Checklist",
  schema: z.object({
    title: DynamicString,
    summary: DynamicString.optional(),
    changed: DynamicString.optional(),
    isPrivate: DynamicBoolean.optional(),
    open: DynamicBoolean.optional(),
    items: DynamicValue.optional(),
  }),
};

const ListGroupApi = {
  name: "ListGroup",
  schema: z.object({
    heading: DynamicString,
    // The rows and the people live in the data model.
    rows: DynamicValue,
    people: DynamicValue.optional(),
  }),
};

const NoteApi = {
  name: "Note",
  schema: z.object({
    title: DynamicString,
    text: DynamicString.optional(),
    changed: DynamicString.optional(),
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
      onPause={props.onPause}
      onResume={props.onResume}
      onAddTime={props.onAddTime}
      onCancel={props.onCancel}
      onRestart={props.onRestart}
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
    />
  </Marked>
));

const Checklist = createComponentImplementation(ChecklistApi, ({ props }) => (
  <Marked>
    <ChecklistView
      title={props.title}
      summary={props.summary}
      changed={props.changed}
      isPrivate={props.isPrivate}
      open={props.open}
      items={asArray<ChecklistItem>(props.items)}
    />
  </Marked>
));

const Note = createComponentImplementation(NoteApi, ({ props }) => (
  <Marked>
    <NoteView title={props.title} text={props.text} changed={props.changed} />
  </Marked>
));

const ListGroup = createComponentImplementation(ListGroupApi, ({ props }) => (
  <Marked>
    <ListGroupView
      heading={props.heading}
      rows={asArray<ListGroupRow>(props.rows)}
      people={asArray<ListGroupPerson>(props.people)}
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
  [TimerCard, AlarmCard, Checklist, Note, ListGroup, VeryLongList],
  [],
);

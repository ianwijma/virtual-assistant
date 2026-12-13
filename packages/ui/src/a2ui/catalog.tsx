import { createComponentImplementation } from "@a2ui/react";
import { Catalog } from "@a2ui/web_core";
import { CommonSchemas } from "@a2ui/web_core/v1_0";
import { z } from "zod";
import {
  AlarmCardView,
  type ChecklistItem,
  ChecklistView,
  NoteView,
  TimerCardView,
  type TimerStateWord,
} from "./cards";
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
const TimerCardApi = {
  name: "TimerCard",
  schema: z.object({
    label: DynamicString.optional(),
    timeText: DynamicString.optional(),
    place: DynamicString.optional(),
    state: DynamicString.optional(),
    onStop: Action.optional(),
    onSnooze: Action.optional(),
  }),
};

const AlarmCardApi = {
  name: "AlarmCard",
  schema: z.object({
    label: DynamicString.optional(),
    timeText: DynamicString.optional(),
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
    isPrivate: DynamicBoolean.optional(),
    open: DynamicBoolean.optional(),
    items: DynamicValue.optional(),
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

const TimerCard = createComponentImplementation(TimerCardApi, ({ props }) => (
  <TimerCardView
    label={props.label ?? ""}
    timeText={props.timeText ?? ""}
    place={props.place}
    state={timerState(props.state)}
    onStop={props.onStop}
    onSnooze={props.onSnooze}
  />
));

const AlarmCard = createComponentImplementation(AlarmCardApi, ({ props }) => (
  <AlarmCardView
    label={props.label ?? ""}
    timeText={props.timeText ?? ""}
    place={props.place}
    enabled={props.enabled ?? true}
    ringing={props.state === "ringing"}
    onStop={props.onStop}
    onSnooze={props.onSnooze}
  />
));

const Checklist = createComponentImplementation(ChecklistApi, ({ props }) => (
  <ChecklistView
    title={props.title}
    summary={props.summary}
    isPrivate={props.isPrivate}
    open={props.open}
    items={asArray<ChecklistItem>(props.items)}
  />
));

const Note = createComponentImplementation(NoteApi, ({ props }) => (
  <NoteView title={props.title} text={props.text} changed={props.changed} />
));

const VeryLongList = createComponentImplementation(
  VeryLongListApi,
  ({ props }) => (
    <VeryLongListView
      rows={asArray<{ title: string; description?: string }>(props.rows)}
      height={props.height}
    />
  ),
);

/** Our catalog, version 1: the components a bundled or server layout may use. */
export const heemCatalog = new Catalog(
  heemCatalogId,
  "1.0", // The A2UI protocol version it targets.
  [TimerCard, AlarmCard, Checklist, Note, VeryLongList],
  [],
);

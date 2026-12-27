import type { Bridge } from "@heem/bridge";
import {
  AlarmCardView,
  CardGoneLine,
  OverWindow,
  ReminderCardView,
  TimerCardView,
  type TimerStateWord,
  WaitLine,
} from "@heem/ui";
import { useMemo, useState } from "react";
import { useNotifications } from "../overview/useNotifications";
import { type FormTarget, TimerForms } from "../timers/TimerForms";
import {
  LargeTimer,
  TimerSheet,
  type TimerSheetAction,
} from "../timers/TimerSheet";
import {
  allRows,
  useTimerActions,
  useTimerRows,
} from "../timers/useTimerActions";
import { useSharedTimersCopy } from "../timers/useTimersCopy";
import { useStillThere } from "./useStillThere";

/**
 * A card that points at a timer, an alarm or a reminder, drawn as what that
 * entry really is. Its buttons send what the Timers screen's buttons send.
 */
export function TimerEntryCard({
  bridge,
  timerId,
  locked,
  large,
}: {
  bridge: Bridge;
  timerId: string;
  locked: boolean;
  large: boolean;
}) {
  const copy = useSharedTimersCopy(bridge);
  const notifications = useNotifications(bridge);
  const one = useMemo(
    () => ({
      ...copy,
      timers: copy.timers.filter((entry) => entry.timer.timer_id === timerId),
    }),
    [copy, timerId],
  );
  const { model, byId, rings } = useTimerRows(one, copy.now, notifications);
  const actions = useTimerActions(bridge, byId, rings);
  const row = allRows(model)[0];
  const kind = byId.get(timerId)?.timer.kind;
  const presence = useStillThere(row !== undefined);
  const [sheetOpen, setSheetOpen] = useState(false);
  const [form, setForm] = useState<FormTarget | undefined>();
  const [place, setPlace] = useState<HTMLDivElement | null>(null);

  // The form that changes it. It stays when the timer goes, with what was typed
  // in it: Save then sets a new one.
  const forms = (
    <TimerForms
      form={form}
      editing={form?.timerId ? byId.get(form.timerId)?.timer : undefined}
      copy={copy}
      now={copy.now}
      write={actions.write}
      onClose={() => setForm(undefined)}
    />
  );

  if (!row || !kind) {
    return (
      <div ref={setPlace} className="flex min-w-[0] flex-col">
        {presence === "gone" ? <CardGoneLine /> : <WaitLine />}
        <OverWindow from={place}>
          {null}
          {forms}
        </OverWindow>
      </div>
    );
  }

  const perform = (action: TimerSheetAction) => {
    if (action === "edit") {
      setSheetOpen(false);
      setForm({ kind, timerId });
      return;
    }
    actions.perform(action, timerId);
    if (action === "cancel" || action === "stop" || action === "snooze") {
      setSheetOpen(false);
    }
  };
  const open = () => setSheetOpen(true);
  const stop = () => perform("stop");
  const snooze = () => perform("snooze");

  return (
    <div ref={setPlace} className="flex min-w-[0] flex-col">
      {large ? (
        <LargeTimer row={row} kind={kind} onAction={perform} />
      ) : kind === "timer" ? (
        <TimerCardView
          plain
          label={row.label}
          timeText={row.time_text}
          endsAtText={row.ends_at_text || undefined}
          place={row.place}
          state={row.state as TimerStateWord}
          onOpen={open}
          onStop={stop}
          onSnooze={snooze}
          onPause={() => perform("pause")}
          onResume={() => perform("resume")}
        />
      ) : kind === "alarm" ? (
        <AlarmCardView
          plain
          label={row.label}
          timeText={row.time_text}
          repeatText={row.repeat_text || undefined}
          place={row.place}
          enabled={row.enabled}
          ringing={row.state === "ringing"}
          onOpen={open}
          onStop={stop}
          onSnooze={snooze}
          onToggle={() => actions.switchAlarm(timerId)}
        />
      ) : (
        <ReminderCardView
          plain
          label={row.label}
          whenText={row.when_text || undefined}
          timeText={row.time_text || undefined}
          state={row.state as TimerStateWord}
          onOpen={open}
          onStop={stop}
          onSnooze={snooze}
        />
      )}
      <OverWindow from={place}>
        <TimerSheet
          open={sheetOpen && !locked}
          row={row}
          kind={kind}
          onClose={() => setSheetOpen(false)}
          onAction={perform}
        />
        {forms}
      </OverWindow>
    </div>
  );
}

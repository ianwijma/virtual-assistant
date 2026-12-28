import { Timer } from "@heem/assets/icons";
import type { Bridge, TimerKind } from "@heem/bridge";
import { Icon, IconBox, PageHead, TopBar } from "@heem/ui";
import { useEffect, useState } from "react";
import { BundledLayoutScreen } from "../../layouts";
import { NarrowPage } from "../layout/NarrowPage";
import type { WidthClass } from "../layout/width";
import { useNotifications } from "../overview/useNotifications";
import { useQuiet } from "../quiet/QuietProvider";
import { NewMenu } from "./NewMenu";
import { type FormTarget, TimerForms } from "./TimerForms";
import { TimerSheet, type TimerSheetAction } from "./TimerSheet";
import { allRows, useTimerActions, useTimerRows } from "./useTimerActions";
import { useTimersCopy } from "./useTimersCopy";

export type TimersAreaProps = {
  bridge: Bridge;
  /** The time now, in milliseconds. Without it the area reads the clock. */
  now?: number;
  widthClass: WidthClass;
  /** Start a new one of this kind. Another `at` asks again. */
  newRequest?: { kind: TimerKind; at: number };
};

/**
 * The timers area: the timers, alarms and reminders in one stream, a ringing
 * one first, and the one "New" button. A touch on one lifts it into its sheet.
 * Every write goes to the core's copy through the bridge. A ringing timer or
 * alarm is read from the copy of this device; a due reminder arrives as a
 * notification and is answered through it.
 */
export function TimersArea({
  bridge,
  now: nowGiven,
  widthClass,
  newRequest,
}: TimersAreaProps) {
  const copy = useTimersCopy(bridge);
  const now = nowGiven ?? copy.now;
  const notifications = useNotifications(bridge);
  const [sheetId, setSheetId] = useState<string | undefined>();
  const [sheetOpen, setSheetOpen] = useState(false);
  const [form, setForm] = useState<FormTarget | undefined>();
  const newKind = newRequest?.kind;
  const newAt = newRequest?.at;
  useEffect(() => {
    if (newKind && newAt !== undefined) setForm({ kind: newKind });
  }, [newKind, newAt]);
  const wide = widthClass === "wide";
  const { waitingCount } = useQuiet();

  const { model, byId, rings } = useTimerRows(copy, now, notifications);
  const actions = useTimerActions(bridge, byId, rings);

  const anyRinging =
    model.ringing_timers.length +
      model.ringing_alarms.length +
      model.ringing_reminders.length >
    0;
  const sheetRow = allRows(model).find((row) => row.timer_id === sheetId);
  const sheetKind = sheetId ? byId.get(sheetId)?.timer.kind : undefined;

  const perform = (action: TimerSheetAction, timerId: string) => {
    if (action === "edit") {
      const kind = byId.get(timerId)?.timer.kind;
      if (kind) {
        setSheetOpen(false);
        setForm({ kind, timerId });
      }
      return;
    }
    actions.perform(action, timerId);
    if (action === "cancel" || action === "stop" || action === "snooze") {
      setSheetOpen(false);
    }
  };

  const act = (name: string, context: Record<string, unknown>) => {
    const timerId = String(context.timer_id ?? "");
    if (name === "timer.open") {
      setSheetId(timerId);
      setSheetOpen(true);
      return;
    }
    if (name === "timer.switch") {
      actions.switchAlarm(timerId);
      return;
    }
    const action = name.replace(/^timer\./, "") as TimerSheetAction;
    if (
      action === "pause" ||
      action === "resume" ||
      action === "stop" ||
      action === "snooze"
    ) {
      perform(action, timerId);
    }
  };

  const sheets = (
    <>
      <TimerSheet
        open={sheetOpen}
        row={sheetRow}
        kind={sheetKind}
        onClose={() => setSheetOpen(false)}
        onAction={(action) => {
          if (sheetId) perform(action, sheetId);
        }}
      />
      <TimerForms
        form={form}
        editing={form?.timerId ? byId.get(form.timerId)?.timer : undefined}
        copy={copy}
        now={now}
        save={actions.save}
        onClose={() => setForm(undefined)}
      />
    </>
  );

  const screen = (
    <BundledLayoutScreen
      screen="timers"
      bridge={bridge}
      dataModel={{ ...model }}
      onAction={act}
    />
  );

  const page = wide ? (
    <div className="flex max-w-[640px] flex-col gap-2">
      <div className="flex items-start gap-4">
        <PageHead
          className="min-w-[0] flex-1"
          leading={
            <IconBox large>
              <Icon icon={Timer} />
            </IconBox>
          }
          title="Timers"
          sentence="Timers, alarms and reminders of the household."
          waitingCount={waitingCount}
        />
        <NewMenu wide quiet={anyRinging} onPick={(kind) => setForm({ kind })} />
      </div>
      {screen}
    </div>
  ) : (
    <>
      <NarrowPage bar={<TopBar title="Timers" waitingCount={waitingCount} />}>
        {screen}
      </NarrowPage>
      <NewMenu
        quiet={anyRinging}
        onPick={(kind) => setForm({ kind })}
        className="absolute! right-[calc(0.75rem+var(--safe-right,0px))] bottom-[calc(var(--tab-bar-room,calc(var(--s-16)_+_var(--s-8)))_+_var(--safe-bottom,0px))]"
      />
    </>
  );
  // One element for both widths: the sheets keep what was typed when a phone
  // is turned or a window gets another size.
  return (
    <div
      className={
        wide
          ? "relative h-full min-h-[0] overflow-y-auto p-5"
          : "absolute inset-[0px]"
      }
    >
      {page}
      {sheets}
    </div>
  );
}

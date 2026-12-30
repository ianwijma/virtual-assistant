import type { Bridge } from "@heem/bridge";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { EnrolmentView, type EnrolmentViewProps } from "./EnrolmentView";
import type { EnrolmentRecorder } from "./recorder";
import type { EnrolmentApp, EnrolmentScreen } from "./screen";
import { useEnrolment } from "./useEnrolment";

export type EnrolmentAreaProps = {
  bridge: Bridge;
  recorder: EnrolmentRecorder;
  app: EnrolmentApp;
  /** The connection to home. Not connected while sending shows "not saved". */
  connected?: boolean;
  /** Desktop only: the microphone picker, such as the app's `MicrophoneSetting`. */
  microphonePicker?: ReactNode;
  /** Opens the phone's app settings, for "Open settings". */
  onOpenSystemSettings?: () => void;
  /** Opens the page that explains the certificate, for "Show how" in a browser. */
  onShowCertificate?: () => void;
  /** The assistant's whole figure at a size; without it the placeholder stands in. */
  figure?: EnrolmentViewProps["figure"];
  /** The first set-up: record as soon as the state has arrived. */
  startAtOnce?: boolean;
  /** "Done" was pressed after the voice was saved. */
  onDone?: () => void;
  /** The run was stopped or left: nothing is kept. */
  onStopped?: () => void;
  /** The set-up in a browser: "Not now" on the pages without a microphone. */
  onNotNow?: () => void;
  /** Told which screen shows, for the settings list's value. Undefined until the first state. */
  onScreenKind?: (kind: EnrolmentScreen["kind"] | undefined) => void;
  /** False while the page is hidden: a running recording is stopped then. */
  active?: boolean;
  /**
   * A request to leave the page, counted up by the app. While recording it
   * shows the "Stop recording?" sheet (screen 9) first; the area then calls
   * `onLeaveAllowed` once the recording is stopped. Otherwise it calls it at
   * once.
   */
  leaveRequest?: number;
  onLeaveAllowed?: () => void;
  /** The person stayed (Keep recording), or the recording ended some other way: the destination is dropped. */
  onLeaveDropped?: () => void;
};

/**
 * The page "Your voice": the flow of `useEnrolment` drawn by `EnrolmentView`.
 * It draws nothing until the first state has arrived. The page head and the
 * settings shell belong to the app.
 */
export function EnrolmentArea({
  bridge,
  recorder,
  app,
  connected,
  microphonePicker,
  onOpenSystemSettings,
  onShowCertificate,
  figure,
  startAtOnce,
  onDone,
  onStopped,
  onNotNow,
  onScreenKind,
  active,
  leaveRequest = 0,
  onLeaveAllowed,
  onLeaveDropped,
}: EnrolmentAreaProps) {
  const { screen, actions, levelDbfs } = useEnrolment({
    bridge,
    recorder,
    connected,
    onOpenSystemSettings,
    onShowCertificate,
    startAtOnce,
    onDone,
    onStopped,
    active,
  });
  const kind = screen?.kind;
  useEffect(() => onScreenKind?.(kind), [kind, onScreenKind]);

  // A request to leave waits for the answer on the "Stop recording?" sheet.
  const [seenLeaveRequest, setSeenLeaveRequest] = useState(leaveRequest);
  const [leavePending, setLeavePending] = useState(false);
  const asking = screen?.kind === "recording" && screen.confirmStop;
  // Only Stop on the sheet lets the page be left; any other way out of the
  // recording (an error, say) drops the waiting destination.
  const stopChosen = useRef(false);
  const sheetActions = useMemo(
    () => ({
      ...actions,
      stop: () => {
        stopChosen.current = true;
        actions.stop();
      },
    }),
    [actions],
  );
  useEffect(() => {
    if (leaveRequest === seenLeaveRequest) return;
    setSeenLeaveRequest(leaveRequest);
    if (kind === "recording") {
      stopChosen.current = false;
      setLeavePending(true);
      actions.back();
    } else onLeaveAllowed?.();
  }, [leaveRequest, seenLeaveRequest, kind, actions, onLeaveAllowed]);
  useEffect(() => {
    if (!leavePending) return;
    if (kind !== "recording") {
      setLeavePending(false);
      if (stopChosen.current) onLeaveAllowed?.();
      else onLeaveDropped?.();
      stopChosen.current = false;
    } else if (!asking) {
      // Keep recording was chosen: stay.
      setLeavePending(false);
      onLeaveDropped?.();
    }
  }, [leavePending, kind, asking, onLeaveAllowed, onLeaveDropped]);
  if (!screen) return null;
  return (
    <EnrolmentView
      screen={screen}
      actions={sheetActions}
      app={app}
      level={levelDbfs}
      microphonePicker={microphonePicker}
      figure={figure}
      onNotNow={onNotNow}
    />
  );
}

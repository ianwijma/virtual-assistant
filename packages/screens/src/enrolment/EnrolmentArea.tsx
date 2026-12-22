import type { Bridge } from "@heem/bridge";
import { type ReactNode, useEffect } from "react";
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
  /** The assistant's whole figure at a size; without it the placeholder stands in. */
  figure?: EnrolmentViewProps["figure"];
  /** Told which screen shows, for the settings list's value. Undefined until the first state. */
  onScreenKind?: (kind: EnrolmentScreen["kind"] | undefined) => void;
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
  figure,
  onScreenKind,
}: EnrolmentAreaProps) {
  const { screen, actions, levelDbfs } = useEnrolment({
    bridge,
    recorder,
    connected,
    onOpenSystemSettings,
  });
  const kind = screen?.kind;
  useEffect(() => onScreenKind?.(kind), [kind, onScreenKind]);
  if (!screen) return null;
  return (
    <EnrolmentView
      screen={screen}
      actions={actions}
      app={app}
      level={levelDbfs}
      microphonePicker={microphonePicker}
      figure={figure}
    />
  );
}

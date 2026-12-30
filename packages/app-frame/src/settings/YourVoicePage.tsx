import type { Bridge } from "@heem/bridge";
import {
  type EnrolmentApp,
  EnrolmentArea,
  type EnrolmentRecorder,
  type EnrolmentScreen,
  enrolmentSentence,
  useDrawnAsPhone,
} from "@heem/screens";
import { PageHead } from "@heem/ui";
import type { ReactNode } from "react";

/** What the page "Your voice" needs from the app. */
export type YourVoiceSetup = {
  bridge: Bridge;
  recorder: EnrolmentRecorder;
  /** The desktop shows the microphone picker, the phone does not. */
  app: EnrolmentApp;
  /** The connection to home. */
  connected?: boolean;
  /** Opens the phone's app settings, for "Open settings". */
  onOpenSystemSettings?: () => void;
  /** Opens the page that explains the certificate, for "Show how" in a browser. */
  onShowCertificate?: () => void;
};

type ScreenKind = EnrolmentScreen["kind"];

/** The value of the row "Your voice" in the Voice list, as the board shows it. */
export function yourVoiceValue(kind: ScreenKind | undefined) {
  switch (kind) {
    case undefined:
      return undefined;
    case "start":
      return "Not recorded";
    case "microphone_failed":
      return "Not ready";
    case "recording":
    case "very_quiet":
    case "sending":
    case "not_saved":
      return "Recording";
    case "done":
    case "recorded":
    case "new_wake_word":
    case "record_again":
      return "Recorded";
  }
}

/**
 * The page "Your voice": the page head, then the enrolment area. The page
 * head belongs to the settings; the screens come from `@heem/screens`.
 */
export function YourVoicePage({
  setup,
  kind,
  onScreenKind,
  microphonePicker,
  mutedNotice,
  active,
  leaveRequest,
  onLeaveAllowed,
  onLeaveDropped,
}: {
  setup: YourVoiceSetup;
  /** Says that the microphone is muted, so that nothing can be recorded. */
  mutedNotice?: ReactNode;
  /** False while the page is hidden: a running recording is stopped. */
  active?: boolean;
  /** Counted up to ask the area to leave; see `EnrolmentArea`. */
  leaveRequest?: number;
  onLeaveAllowed?: () => void;
  onLeaveDropped?: () => void;
  /** The screen that shows now, as the area reported it. */
  kind: ScreenKind | undefined;
  onScreenKind: (kind: ScreenKind | undefined) => void;
  microphonePicker?: ReactNode;
}) {
  const phone = useDrawnAsPhone(setup.app);
  return (
    <div className="flex min-h-[0] min-w-[0] flex-1 flex-col gap-4 overflow-y-auto p-4">
      {/* The phone's top bar holds the title, and its view holds the sentence. */}
      {phone ? null : (
        <PageHead
          path={["Settings", "Voice", "Your voice"]}
          title="Your voice"
          sentence={kind ? enrolmentSentence({ kind }) : undefined}
        />
      )}
      {mutedNotice}
      <EnrolmentArea
        bridge={setup.bridge}
        recorder={setup.recorder}
        app={setup.app}
        connected={setup.connected}
        microphonePicker={phone ? undefined : microphonePicker}
        onOpenSystemSettings={setup.onOpenSystemSettings}
        onShowCertificate={setup.onShowCertificate}
        onScreenKind={onScreenKind}
        active={active}
        leaveRequest={leaveRequest}
        onLeaveAllowed={onLeaveAllowed}
        onLeaveDropped={onLeaveDropped}
      />
    </div>
  );
}

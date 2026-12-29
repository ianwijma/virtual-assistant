import type { Bridge } from "@heem/bridge";
import {
  type EnrolmentApp,
  EnrolmentCard,
  EnrolmentNewWakeWordCard,
  newWakeWords,
} from "@heem/screens";
import { useEnrolmentState } from "../enrolment/useEnrolmentState";
import { usePlatform } from "../platform/PlatformProvider";

/**
 * The card under the assistant's figure: "Record your voice" while no voice is
 * recorded, "<name> has a new wake word" while a voice is recorded and a wake
 * word is still to record. Each hides itself once it is closed on this device.
 * Nothing shows until the core's state has arrived, nor on a device that cannot
 * record.
 */
export function EnrolmentCards({
  bridge,
  app,
  onRecord,
}: {
  bridge: Bridge;
  app: EnrolmentApp;
  /** "Record": opens the settings page "Your voice". */
  onRecord: () => void;
}) {
  const { enrolment } = usePlatform();
  const state = useEnrolmentState(bridge);
  if (!state || !enrolment) return null;
  const { closedCards } = enrolment;
  return (
    <>
      <EnrolmentCard
        app={app}
        closedCards={closedCards}
        voiceRecorded={state.recorded_since !== undefined}
        onRecord={onRecord}
      />
      <EnrolmentNewWakeWordCard
        app={app}
        closedCards={closedCards}
        newWakeWords={newWakeWords(state)}
        onRecord={onRecord}
      />
    </>
  );
}

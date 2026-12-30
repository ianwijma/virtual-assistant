import { Microphone } from "@heem/assets/icons";
import { Icon, Link, SetupPane } from "@heem/ui";
import { aboutSeconds, certificateWords, readAndSay } from "./copy";
import type { WakeWordName } from "./screen";

export type EnrolmentSetupStepProps = {
  assistantName: string;
  wakeWords: WakeWordName[];
  /** How many steps the set-up has, and this one's place, counted from 0. */
  stepCount: number;
  stepIndex: number;
  onStart: () => void;
  onNotNow: () => void;
  onBack?: () => void;
  /**
   * Given in a browser that does not trust the certificate of home: the step
   * says so, and shows how in place of Start.
   */
  onShowCertificate?: () => void;
};

/**
 * The last step of the first set-up: teach the assistant the person's voice.
 * Start records inside the set-up; "Not now" skips the step.
 */
export function EnrolmentSetupStep({
  assistantName,
  wakeWords,
  stepCount,
  stepIndex,
  onStart,
  onNotNow,
  onBack,
  onShowCertificate,
}: EnrolmentSetupStepProps) {
  return (
    <SetupPane
      stepCount={stepCount}
      step={stepIndex}
      onBack={onBack}
      symbol={<Icon icon={Microphone} />}
      title={
        onShowCertificate
          ? certificateWords.title
          : `Teach ${assistantName} your voice`
      }
      lead={
        onShowCertificate
          ? certificateWords.text
          : `About ${aboutSeconds(wakeWords.length)} seconds. ${readAndSay(wakeWords)} It stays on your home server.`
      }
      continueLabel={onShowCertificate ? certificateWords.button : "Start"}
      onContinue={onShowCertificate ?? onStart}
      alternative={
        <div className="flex justify-center">
          <Link onClick={onNotNow}>Not now</Link>
        </div>
      }
    />
  );
}

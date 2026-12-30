import { Banner, Button } from "@heem/ui";
import type { SoundProblem, WakeWordProblem } from "./browserSound";

type Problem = SoundProblem | WakeWordProblem;

const words: Record<Problem, { says: string; button: string }> = {
  needs_touch: {
    says: "Heem does not hear the wake word yet.",
    button: "Start listening",
  },
  refused: {
    says: "Heem may not use the microphone. Allow it in the browser, then try again. You can still type.",
    button: "Try again",
  },
  no_microphone: {
    says: "No microphone was found. Connect one, then try again. You can still type.",
    button: "Try again",
  },
  taken: {
    says: "The microphone is not available. Another app may be using it. You can still type.",
    button: "Try again",
  },
  no_certificate: {
    says: "To talk, this device needs the certificate of your home. You can still type.",
    button: "Show how",
  },
  no_sound: {
    says: "The browser plays no sound yet. You can read what the assistant says.",
    button: "Turn on sound",
  },
};

/**
 * Why talking does not work in this browser, or why the wake word is not heard,
 * and what the person can do.
 */
export function SoundNotice(props: {
  problem: Problem;
  /** At the touch itself, which the browser may want before it plays. */
  onTryAgain: () => void;
  /** The page that explains the certificate, on the plain address of home. */
  onShowCertificate: () => void;
}) {
  const { says, button } = words[props.problem];
  const isCertificate = props.problem === "no_certificate";
  return (
    <Banner
      kind="warning"
      action={
        <Button
          size="small"
          onClick={isCertificate ? props.onShowCertificate : props.onTryAgain}
        >
          {button}
        </Button>
      }
    >
      {says}
    </Banner>
  );
}

import type { AudioFrame } from "@heem/bridge";
import { Button } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { browserMicrophone, type Microphone } from "./microphone";

type Step = "idle" | "listening" | "asking";

/**
 * A Test button that listens to the admin. The page hears until they press Stop, or for a
 * few seconds, and then shows what `onHeard` makes of it.
 */
export function MicrophoneTest(props: {
  /** What to say, shown while the page listens. */
  prompt: string;
  /** Asks the server; resolves with the line to show. */
  onHeard: (frames: AudioFrame[]) => Promise<string>;
  /** A reason the test is off; shown in place of the result. */
  off?: string;
  /** For the preview only: a result already shown, or the page while it listens. */
  initialResult?: string;
  initialStep?: Step;
  microphone?: Microphone;
}) {
  const microphone = props.microphone ?? browserMicrophone;
  const [step, setStep] = useState<Step>(props.initialStep ?? "idle");
  const [line, setLine] = useState(props.initialResult ?? "");
  const stop = useRef<AbortController>(undefined);
  // Leaving the page lets go of the microphone.
  useEffect(() => () => stop.current?.abort(), []);

  const test = async () => {
    const mine = new AbortController();
    stop.current = mine;
    setLine("");
    setStep("listening");
    try {
      const frames = await microphone(mine.signal);
      setStep("asking");
      setLine(await props.onHeard(frames));
    } catch (error) {
      setLine(error instanceof Error ? error.message : String(error));
    } finally {
      setStep("idle");
    }
  };

  return (
    <div className="flex min-w-[0] items-center gap-3">
      {step === "listening" ? (
        <Button
          size="small"
          kind="primary"
          onClick={() => stop.current?.abort()}
        >
          Stop
        </Button>
      ) : (
        <Button
          size="small"
          waiting={step === "asking"}
          disabled={props.off !== undefined}
          onClick={test}
        >
          Test
        </Button>
      )}
      <span className="type-body min-w-[0] text-text-2" role="status">
        {props.off ?? (step === "listening" ? props.prompt : line)}
      </span>
    </div>
  );
}

import type { AudioFrame } from "@heem/bridge";
import { Button } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { CONNECTION_LOST } from "../../models/modelStates";
import type { SpeechApi } from "./api";
import { browserMicrophone, type Microphone } from "./microphone";

type Step = "idle" | "listening" | "asking";

/** The recording that runs: Stop sends it, leaving throws it away. */
type Recording = { stop: AbortController; leave: AbortController };

/**
 * A Test button that listens to the admin. The page hears until they press Stop, or for a
 * few seconds, and then shows what `onHeard` makes of it. Leaving the page or losing the
 * connection closes the microphone and sends nothing.
 */
export function MicrophoneTest(props: {
  speechApi: SpeechApi;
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
  const { speechApi } = props;
  const microphone = props.microphone ?? browserMicrophone;
  const [step, setStep] = useState<Step>(props.initialStep ?? "idle");
  const [line, setLine] = useState(props.initialResult ?? "");
  const recording = useRef<Recording>(undefined);

  useEffect(() => () => recording.current?.leave.abort(), []);

  /** What was said; none when the recording was thrown away. */
  const listen = async () => {
    const mine = { stop: new AbortController(), leave: new AbortController() };
    recording.current = mine;
    const { signal: left } = mine.leave;
    const stopHearing = speechApi.onConnectionLost(() => {
      if (left.aborted) return;
      mine.leave.abort();
      setLine(CONNECTION_LOST);
      setStep("idle");
    });
    try {
      const frames = await microphone({ stop: mine.stop.signal, leave: left });
      return left.aborted ? undefined : frames;
    } catch (error) {
      if (left.aborted) return undefined;
      throw error;
    } finally {
      // From here on a lost connection is told by the request itself.
      stopHearing();
      if (recording.current === mine) recording.current = undefined;
    }
  };

  const test = async () => {
    setLine("");
    setStep("listening");
    try {
      const frames = await listen();
      if (!frames) return;
      setStep("asking");
      setLine(await props.onHeard(frames));
    } catch (error) {
      setLine(error instanceof Error ? error.message : String(error));
    }
    setStep("idle");
  };

  return (
    <div className="flex min-w-[0] items-center gap-3">
      {step === "listening" ? (
        <Button
          size="small"
          kind="primary"
          onClick={() => recording.current?.stop.abort()}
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

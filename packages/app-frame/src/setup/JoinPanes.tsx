import { Lock, Users } from "@heem/assets/icons";
import { Banner, ChoiceCard, Code, RadioGroup } from "@heem/ui";
import { useState } from "react";
import { SetupPane } from "./Pane";
import { useWalk } from "./useWalk";

/** How a household device joins without an email address (decision 2660). */
export type JoinWay = "ask" | "invite";

const CODE_LENGTH = 6;

/** Runs `action`, and keeps why it did not work. It stays busy once it did. */
function useAsking(action: () => Promise<void>) {
  const [isAsking, setIsAsking] = useState(false);
  const [problem, setProblem] = useState("");
  const ask = async () => {
    setIsAsking(true);
    setProblem("");
    try {
      await action();
    } catch (error) {
      setProblem(String(error));
      setIsAsking(false);
    }
  };
  return { ask, isAsking, problem, setProblem };
}

/** Ask an admin, or type an invite code. */
export function JoinPane(props: {
  step: number;
  steps: number;
  walk: boolean;
  /** What the device is called in the texts: "browser", "tablet". */
  device: string;
  way: JoinWay;
  onWayChange: (way: JoinWay) => void;
  onBack: () => void;
  /** Goes on to the invite. */
  onInvite: () => void;
  /** Asks an admin, and then shows the waiting. Rejects with why it did not. */
  onAsk: () => Promise<void>;
}) {
  const { ask, isAsking, problem } = useAsking(props.onAsk);
  const goOn = () => {
    if (props.way === "invite") props.onInvite();
    else void ask();
  };
  useWalk(props.walk, "join", goOn);
  return (
    <SetupPane
      step={props.step}
      steps={props.steps}
      symbol={Users}
      title="How do you want to join?"
      lead="Choose one."
      onBack={isAsking ? undefined : props.onBack}
      waiting={isAsking}
      onContinue={goOn}
    >
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      <RadioGroup
        value={props.way}
        onValueChange={(value) => props.onWayChange(value as JoinWay)}
        aria-label="How do you want to join?"
        className="flex flex-col gap-2"
      >
        <ChoiceCard
          value="ask"
          title="Ask an admin"
          description={`An admin approves this ${props.device}.`}
        />
        <ChoiceCard
          value="invite"
          title="I have an invite code"
          description="Type the six digits."
        />
      </RadioGroup>
    </SetupPane>
  );
}

/** The six digits of an invite. */
export function InvitePane(props: {
  step: number;
  steps: number;
  code: string;
  onCodeChange: (code: string) => void;
  onBack: () => void;
  /**
   * Hands the code to the server, asks to join with it, and then shows the
   * waiting. Rejects with why it did not.
   */
  onGive: () => Promise<void>;
}) {
  const { ask, isAsking, problem, setProblem } = useAsking(props.onGive);
  return (
    <SetupPane
      step={props.step}
      steps={props.steps}
      symbol={Lock}
      title="Enter your invite code"
      lead="An admin gives you this code."
      onBack={isAsking ? undefined : props.onBack}
      continueOff={props.code.length < CODE_LENGTH}
      waiting={isAsking}
      onContinue={ask}
    >
      <Code
        aria-label="Invite code"
        length={CODE_LENGTH}
        value={props.code}
        onValueChange={(code) => {
          props.onCodeChange(code);
          setProblem("");
        }}
        error={problem !== ""}
        message={problem}
        waiting={isAsking}
      />
    </SetupPane>
  );
}

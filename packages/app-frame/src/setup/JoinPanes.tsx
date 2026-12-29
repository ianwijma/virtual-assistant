import { Lock, Users } from "@heem/assets/icons";
import { ChoiceCard, Code, RadioGroup } from "@heem/ui";
import { useState } from "react";
import { SetupPane } from "./Pane";

/** How a household device joins without an email address (decision 2660). */
export type JoinWay = "ask" | "invite";

const CODE_LENGTH = 6;

/** Ask an admin, or type an invite code. */
export function JoinPane(props: {
  step: number;
  steps: number;
  way: JoinWay;
  onWayChange: (way: JoinWay) => void;
  onBack: () => void;
  onContinue: () => void;
}) {
  return (
    <SetupPane
      step={props.step}
      steps={props.steps}
      symbol={Users}
      title="How do you want to join?"
      lead="Choose one."
      onBack={props.onBack}
      onContinue={props.onContinue}
    >
      <RadioGroup
        value={props.way}
        onValueChange={(value) => props.onWayChange(value as JoinWay)}
        aria-label="How do you want to join?"
        className="flex flex-col gap-2"
      >
        <ChoiceCard
          value="ask"
          title="Ask an admin"
          description="An admin approves this browser."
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
  /** Hands the code to the server and goes on. Rejects with why it did not. */
  onGive: () => Promise<void>;
}) {
  const [checking, setChecking] = useState(false);
  const [problem, setProblem] = useState("");
  const check = async () => {
    setChecking(true);
    setProblem("");
    try {
      await props.onGive();
    } catch (error) {
      setProblem(String(error));
      setChecking(false);
    }
  };
  return (
    <SetupPane
      step={props.step}
      steps={props.steps}
      symbol={Lock}
      title="Enter your invite code"
      lead="An admin gives you this code."
      onBack={checking ? undefined : props.onBack}
      continueOff={props.code.length < CODE_LENGTH}
      waiting={checking}
      onContinue={check}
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
        waiting={checking}
      />
    </SetupPane>
  );
}

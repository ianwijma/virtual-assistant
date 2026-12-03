import { Envelope } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import { Banner, Code, Field } from "@heem/ui";
import { useState } from "react";
import { SetupPane } from "./Pane";
import { requestCode, sendCode } from "./pairing";
import { useWalk } from "./useWalk";

const CODE_LENGTH = 6;

/** Pane four: the email address, then the six boxes for the code that was mailed. */
export function PairingScreen(props: {
  bridge: Bridge;
  step: number;
  steps: number;
  walk: boolean;
  email: string;
  onEmailChange: (email: string) => void;
  onBack: () => void;
  onSignedIn: () => void;
}) {
  const { bridge, email, walk } = props;
  const [code, setCode] = useState(walk ? "123456" : "");
  const [codeSent, setCodeSent] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [problem, setProblem] = useState("");

  const sendEmail = async () => {
    setWaiting(true);
    setProblem("");
    try {
      await requestCode(bridge, email);
      setCodeSent(true);
    } catch (error) {
      setProblem(String(error));
    } finally {
      setWaiting(false);
    }
  };

  const giveCode = () => {
    sendCode(bridge, { email, code });
    props.onSignedIn();
  };

  // Walk mode: send the code, then give it, 2 s apart.
  useWalk(walk, codeSent ? "code" : "email", codeSent ? giveCode : sendEmail);

  if (codeSent) {
    return (
      <SetupPane
        step={props.step}
        steps={props.steps}
        symbol={Envelope}
        title="Enter your code"
        lead={`We sent a code to ${email}.`}
        onBack={() => setCodeSent(false)}
        continueOff={code.length < CODE_LENGTH}
        onContinue={giveCode}
      >
        <Code length={CODE_LENGTH} value={code} onValueChange={setCode} />
      </SetupPane>
    );
  }

  return (
    <SetupPane
      step={props.step}
      steps={props.steps}
      symbol={Envelope}
      title="Sign in"
      lead="We will email you a code."
      onBack={props.onBack}
      continueOff={!email.includes("@")}
      waiting={waiting}
      onContinue={sendEmail}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      <Field
        label="Email"
        type="email"
        value={email}
        onValueChange={props.onEmailChange}
      />
    </SetupPane>
  );
}

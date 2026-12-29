import { Envelope, Lock } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  GoogleCodeBox,
  OPEN_GOOGLE,
  useGoogleCode,
  useHasGoogle,
} from "@heem/screens";
import { Banner, Code, Field } from "@heem/ui";
import { useRef, useState } from "react";
import { SetupPane } from "./Pane";
import { requestCode, sendCode } from "./pairing";
import { useWalk, walkVariant } from "./useWalk";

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
  /** Why the person is asked to sign in again. */
  startProblem?: string;
  /** Opens an address in the person's browser. */
  openPage: (url: string) => Promise<void>;
}) {
  const { bridge, email, walk, openPage } = props;
  // The refused walk gives a wrong code first.
  const refusedWalk = walkVariant === "refused";
  const [code, setCode] = useState(
    walk ? (refusedWalk ? "111111" : "123456") : "",
  );
  const [codeSent, setCodeSent] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [problem, setProblem] = useState(props.startProblem ?? "");
  const [checking, setChecking] = useState(false);
  const [codeProblem, setCodeProblem] = useState("");
  const [refused, setRefused] = useState(false);
  const latestCheck = useRef(0);
  const hasGoogle = useHasGoogle(bridge, !walk);
  const google = useGoogleCode(bridge, "signIn", props.onSignedIn);
  const [pageProblem, setPageProblem] = useState("");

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

  // Wait for the answer. A refusal keeps the person on this pane.
  const giveCode = async (given = code) => {
    const check = ++latestCheck.current;
    setChecking(true);
    setCodeProblem("");
    try {
      await sendCode(bridge, { email, code: given });
      if (check === latestCheck.current) props.onSignedIn();
    } catch (error) {
      if (check !== latestCheck.current) return;
      setCodeProblem(error instanceof Error ? error.message : String(error));
      setRefused(true);
    } finally {
      if (check === latestCheck.current) setChecking(false);
    }
  };

  const backToEmail = () => {
    // The result of a check still open is dropped.
    latestCheck.current += 1;
    setChecking(false);
    setCodeSent(false);
    setCode("");
    setCodeProblem("");
    setRefused(false);
  };

  // Walk mode: send the code, then give it, 2 s apart. The refused walk
  // shows the refusal for 3 s, then gives the right code.
  const walkKey = !codeSent ? "email" : refused ? "retry" : "code";
  useWalk(
    walk,
    walkKey,
    () => {
      if (walkKey === "email") sendEmail();
      else if (walkKey === "retry") {
        setCode("123456");
        giveCode("123456");
      } else giveCode();
    },
    walkKey === "retry" ? 3000 : undefined,
  );

  if (google.code) {
    const { verification_url } = google.code;
    return (
      <SetupPane
        step={props.step}
        steps={props.steps}
        symbol={Lock}
        title="Sign in with Google"
        lead="Type this code on Google's page, here or on another device. Then come back."
        onBack={google.stop}
        continueLabel={OPEN_GOOGLE}
        onContinue={() => {
          openPage(verification_url).catch(() =>
            setPageProblem("The page did not open. Go to it yourself."),
          );
        }}
      >
        <GoogleCodeBox code={google.code} />
        {pageProblem ? <Banner kind="error">{pageProblem}</Banner> : null}
      </SetupPane>
    );
  }

  if (codeSent) {
    return (
      <SetupPane
        step={props.step}
        steps={props.steps}
        symbol={Envelope}
        title="Enter your code"
        lead={`We sent a code to ${email}.`}
        onBack={backToEmail}
        continueOff={code.length < CODE_LENGTH}
        waiting={checking}
        onContinue={() => giveCode()}
      >
        <Code
          length={CODE_LENGTH}
          value={code}
          onValueChange={(value) => {
            setCode(value);
            setCodeProblem("");
          }}
          error={codeProblem !== ""}
          message={codeProblem}
          waiting={checking}
        />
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
      otherWay={
        hasGoogle
          ? {
              label: "Sign in with Google",
              waiting: google.isStarting,
              onClick: () => {
                setProblem("");
                setPageProblem("");
                void google.start();
              },
            }
          : undefined
      }
    >
      {problem || google.problem ? (
        <Banner kind="error">{problem || google.problem}</Banner>
      ) : null}
      <Field
        label="Email"
        type="email"
        value={email}
        onValueChange={props.onEmailChange}
      />
    </SetupPane>
  );
}

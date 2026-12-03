import type { Bridge, Granted } from "@heem/bridge";
import { Banner, Button, Field } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { Pane } from "./Pane";
import { pair, requestCode } from "./pairing";

/** Step two: the email, then the code that was mailed. */
export function PairingScreen(props: {
  bridge: Bridge;
  deviceName: string;
  walk: boolean;
  onGranted: (granted: Granted) => void;
}) {
  const { bridge, deviceName, walk, onGranted } = props;
  const [email, setEmail] = useState(walk ? "alex@example.com" : "");
  const [code, setCode] = useState(walk ? "123456" : "");
  const [codeSent, setCodeSent] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [problem, setProblem] = useState("");

  const sendCode = async () => {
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

  const pairDevice = async () => {
    setWaiting(true);
    setProblem("");
    try {
      onGranted(await pair(bridge, { email, code, deviceName }));
    } catch (error) {
      setProblem(String(error));
      setWaiting(false);
    }
  };

  // Walk mode: send the code, then pair, 2.5 s apart. Each runs once.
  const walked = useRef({ send: false, pair: false });
  const walkSend = useRef(sendCode);
  walkSend.current = sendCode;
  const walkPair = useRef(pairDevice);
  walkPair.current = pairDevice;
  useEffect(() => {
    if (!walk) return;
    if (!codeSent && !walked.current.send) {
      walked.current.send = true;
      const timer = setTimeout(() => walkSend.current(), 2500);
      return () => clearTimeout(timer);
    }
    if (codeSent && !walked.current.pair) {
      walked.current.pair = true;
      const timer = setTimeout(() => walkPair.current(), 2500);
      return () => clearTimeout(timer);
    }
  }, [walk, codeSent]);

  return (
    <Pane
      step={1}
      steps={2}
      title={codeSent ? "Enter the code" : "Sign in with your email"}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {codeSent ? (
        <>
          <Field
            label="Code"
            value={code}
            onValueChange={setCode}
            inputMode="numeric"
            maxLength={6}
          />
          <Button kind="primary" block waiting={waiting} onClick={pairDevice}>
            Pair
          </Button>
        </>
      ) : (
        <>
          <Field
            label="Email"
            type="email"
            value={email}
            onValueChange={setEmail}
          />
          <Button kind="primary" block waiting={waiting} onClick={sendCode}>
            Send code
          </Button>
        </>
      )}
    </Pane>
  );
}

import { EnvelopeSimple } from "@heem/assets/icons";
import type { Bridge, MailSecurity } from "@heem/bridge";
import { Button, Field, Link, Select } from "@heem/ui";
import { type ReactNode, useState } from "react";
import { SETUP_STEP_NAMES, saveMailAccount } from "./firstRun";
import { SetupPane } from "./Pane";
import { useAction } from "./useAction";

const PORT_PROBLEM = "The port must be between 1 and 65535.";

const SECURITY_OPTIONS: { value: MailSecurity; label: string }[] = [
  { value: "tls", label: "TLS" },
  { value: "start_tls", label: "StartTLS" },
  { value: "none", label: "No encryption" },
];

/** Gmail's own server for sending mail. */
const GMAIL = { host: "smtp.gmail.com", port: "465", security: "tls" } as const;

const TWO_STEP_LINK = "https://myaccount.google.com/signinoptions/twosv";
const APP_PASSWORDS_LINK = "https://myaccount.google.com/apppasswords";

/** The help under the fields, for any mail account and for Gmail. */
const HINTS = {
  other: {
    host: "The SMTP server of your mail provider, such as smtp.gmail.com.",
    username: "Often your full email address.",
    password: "Some providers want an app password here.",
    fromAddress: "The codes come from this address.",
  },
  gmail: {
    host: "Filled in for Gmail.",
    username: "Your full Gmail address.",
    password: "The app password from step 3.",
    fromAddress: "Your Gmail address again.",
  },
};

/** The mail account the server sends its codes from, with help to fill it in. */
export function MailPane(props: {
  bridge: Bridge;
  onBack?: () => void;
  onContinue: () => void;
}) {
  const [host, setHost] = useState("");
  const [port, setPort] = useState("465");
  const [security, setSecurity] = useState<MailSecurity>("tls");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [fromAddress, setFromAddress] = useState("");
  const [gmailHelp, setGmailHelp] = useState(false);
  const action = useAction();
  const portProblem = action.problem === PORT_PROBLEM;
  const hints = gmailHelp ? HINTS.gmail : HINTS.other;

  const useGmail = () => {
    setHost(GMAIL.host);
    setPort(GMAIL.port);
    setSecurity(GMAIL.security);
    setGmailHelp(true);
    action.clear();
  };
  const useOther = () => {
    setHost("");
    setGmailHelp(false);
    action.clear();
  };

  const submit = () =>
    action.run(async () => {
      const portNumber = Number(port);
      if (
        port.trim() === "" ||
        !Number.isInteger(portNumber) ||
        portNumber < 1 ||
        portNumber > 65535
      ) {
        throw new Error(PORT_PROBLEM);
      }
      await saveMailAccount(props.bridge, {
        host,
        port: portNumber,
        security,
        username,
        password,
        fromAddress,
      });
      props.onContinue();
    });

  return (
    <SetupPane
      step={1}
      steps={SETUP_STEP_NAMES.length}
      symbol={EnvelopeSimple}
      title="Mail account"
      lead="The assistant sends its codes from this account."
      onBack={props.onBack}
      waiting={action.busy}
      onContinue={submit}
    >
      {gmailHelp ? (
        <GmailSteps onUseOther={useOther} />
      ) : (
        <Button block onClick={useGmail}>
          Use Gmail
        </Button>
      )}
      <Field
        label="Host"
        hint={hints.host}
        value={host}
        onValueChange={setHost}
      />
      <div className="flex flex-col gap-1">
        <div className="grid grid-cols-2 gap-3">
          <Field
            label="Port"
            type="number"
            value={port}
            onValueChange={setPort}
            error={portProblem}
            message={portProblem ? action.problem : undefined}
          />
          <Select
            label="Security"
            options={SECURITY_OPTIONS}
            value={security}
            onValueChange={(value) => setSecurity(value as MailSecurity)}
          />
        </div>
        <span className="type-caption text-text-2">
          Most often 465 with TLS, or 587 with StartTLS.
        </span>
      </div>
      <Field
        label="User name"
        hint={hints.username}
        value={username}
        onValueChange={setUsername}
      />
      <Field
        label="Password"
        type="password"
        hint={hints.password}
        value={password}
        onValueChange={setPassword}
      />
      <Field
        label="From address"
        type="email"
        hint={hints.fromAddress}
        value={fromAddress}
        onValueChange={setFromAddress}
        message={portProblem ? undefined : action.problem || undefined}
      />
    </SetupPane>
  );
}

function OutsideLink(props: { href: string; children: ReactNode }) {
  return (
    <Link href={props.href} target="_blank" rel="noopener noreferrer">
      {props.children}
    </Link>
  );
}

/** How to make a Gmail app password, for someone who has never done it. */
function GmailSteps(props: { onUseOther: () => void }) {
  return (
    <section
      aria-label="Gmail app password"
      className="type-label flex flex-col gap-2 rounded-md bg-control p-3 text-text-2"
    >
      <p className="m-[0]">
        Gmail needs an app password. That is a second password, made by Google,
        for one app only. Your own password does not work here.
      </p>
      <ol className="m-[0] flex list-decimal flex-col gap-2 pl-4">
        <li>
          Turn on{" "}
          <OutsideLink href={TWO_STEP_LINK}>2-Step Verification</OutsideLink> in
          your Google account.
        </li>
        <li>
          Open{" "}
          <OutsideLink href={APP_PASSWORDS_LINK}>App passwords</OutsideLink>.
          Type a name, such as Heem, and create it.
        </li>
        <li>Google shows 16 letters. Copy them into Password below.</li>
      </ol>
      <p className="m-[0]">
        Some work and school accounts do not allow app passwords.
      </p>
      <Link className="self-start" onClick={props.onUseOther}>
        Use another mail account
      </Link>
    </section>
  );
}

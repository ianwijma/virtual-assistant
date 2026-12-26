import { EnvelopeSimple } from "@heem/assets/icons";
import type { Bridge, MailSecurity } from "@heem/bridge";
import { Button, Field, Select } from "@heem/ui";
import { useRef } from "react";
import { GMAIL, GmailSteps, passwordToSend } from "../mail/gmail";
import type { useTypedSecret } from "../typed/useTyped";
import { SETUP_STEP_NAMES, saveMailAccount } from "./firstRun";
import { SetupPane } from "./Pane";
import { useAction } from "./useAction";

const PORT_PROBLEM = "The port must be between 1 and 65535.";

const SECURITY_OPTIONS: { value: MailSecurity; label: string }[] = [
  { value: "tls", label: "TLS" },
  { value: "start_tls", label: "StartTLS" },
  { value: "none", label: "No encryption" },
];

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

/** What is typed in the mail account pane, without the password. */
export type MailDraft = {
  host: string;
  port: string;
  security: MailSecurity;
  username: string;
  fromAddress: string;
  /** The steps for Gmail are open. */
  gmailHelp: boolean;
};

export const EMPTY_MAIL_DRAFT: MailDraft = {
  host: "",
  port: "465",
  security: "tls",
  username: "",
  fromAddress: "",
  gmailHelp: false,
};

/**
 * The mail account the server sends its codes from, with help to fill it in.
 * The set-up keeps the draft: the account is first tried at the email step, so
 * a person may come back here to correct it.
 */
export function MailPane(props: {
  bridge: Bridge;
  draft: MailDraft;
  onDraftChange: (draft: MailDraft) => void;
  password: ReturnType<typeof useTypedSecret>;
  onBack?: () => void;
  onContinue: () => void;
}) {
  const { draft } = props;
  const { host, port, security, username, fromAddress, gmailHelp } = draft;
  const {
    secret: password,
    setSecret: setPassword,
    typeAgain,
  } = props.password;
  const change = (patch: Partial<MailDraft>) =>
    props.onDraftChange({ ...draft, ...patch });
  const action = useAction();
  const portProblem = action.problem === PORT_PROBLEM;
  const hints = gmailHelp ? HINTS.gmail : HINTS.other;

  // The server that was typed before "Use Gmail", for the way back.
  const beforeGmail =
    useRef<Pick<MailDraft, "host" | "port" | "security">>(undefined);
  const useGmail = () => {
    beforeGmail.current = { host, port, security };
    change({
      host: GMAIL.outgoing.host,
      port: String(GMAIL.outgoing.port),
      security: "tls",
      gmailHelp: true,
    });
    action.clear();
  };
  const useOther = () => {
    const { host, port, security } = beforeGmail.current ?? EMPTY_MAIL_DRAFT;
    change({ host, port, security, gmailHelp: false });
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
        password: passwordToSend(host, password),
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
        <GmailSteps passwordField="Password" onUseOther={useOther} />
      ) : (
        <Button block onClick={useGmail}>
          Use Gmail
        </Button>
      )}
      <Field
        label="Host"
        hint={hints.host}
        value={host}
        onValueChange={(value) => change({ host: value })}
      />
      <div className="flex flex-col gap-1">
        <div className="grid grid-cols-2 gap-3">
          <Field
            label="Port"
            type="number"
            value={port}
            onValueChange={(value) => change({ port: value })}
            error={portProblem}
            message={portProblem ? action.problem : undefined}
          />
          <Select
            label="Security"
            options={SECURITY_OPTIONS}
            value={security}
            onValueChange={(value) =>
              change({ security: value as MailSecurity })
            }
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
        onValueChange={(value) => change({ username: value })}
      />
      <Field
        label="Password"
        type="password"
        hint={hints.password}
        value={password}
        onValueChange={setPassword}
        message={typeAgain ? "Type the password again." : undefined}
      />
      <Field
        label="From address"
        type="email"
        hint={hints.fromAddress}
        value={fromAddress}
        onValueChange={(value) => change({ fromAddress: value })}
        message={portProblem ? undefined : action.problem || undefined}
      />
    </SetupPane>
  );
}

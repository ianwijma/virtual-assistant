import { Link } from "@heem/ui";
import type { ReactNode } from "react";

/** Gmail's own servers, both over TLS from the start. */
export const GMAIL = {
  incoming: { host: "imap.gmail.com", port: 993 },
  outgoing: { host: "smtp.gmail.com", port: 465 },
} as const;

const TWO_STEP_LINK = "https://myaccount.google.com/signinoptions/twosv";
const APP_PASSWORDS_LINK = "https://myaccount.google.com/apppasswords";

/** The password to send. Google shows an app password in groups; the spaces between them are not part of it. */
export function passwordToSend(host: string, password: string): string {
  const server = host.trim().toLowerCase();
  return server === GMAIL.incoming.host || server === GMAIL.outgoing.host
    ? password.replace(/\s/g, "")
    : password;
}

/** What to say when Gmail did not take the app password. */
export function gmailRefusal(password: string): string {
  return /^[a-z]{16}$/i.test(password.replace(/\s/g, ""))
    ? "Google did not accept this. Check the address, or make a new app password."
    : "Google did not accept this. This looks like your own password: an app password has 16 letters.";
}

function OutsideLink(props: { href: string; children: ReactNode }) {
  return (
    <Link href={props.href} target="_blank" rel="noopener noreferrer">
      {props.children}
    </Link>
  );
}

/**
 * How to make a Gmail app password, for someone who has never done it.
 * `passwordField` is the name of the field it goes in, below the steps.
 */
export function GmailSteps(props: {
  passwordField: string;
  onUseOther: () => void;
}) {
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
        <li>
          Google shows 16 letters. Copy them into {props.passwordField} below.
        </li>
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

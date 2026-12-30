import type { Bridge, EmailDetails, EmailReference } from "@heem/bridge";
import { useEffect, useState } from "react";
import { useQuiet } from "../quiet/QuietProvider";

/**
 * `gone`: no longer kept, or not for this device. `unreachable`: the server
 * could not be asked.
 */
export type KeptEmail = EmailDetails | "loading" | "gone" | "unreachable";

/** A reference as one word: equal for the same email, named the same way. */
export function emailKey(email: EmailReference): string {
  return email.kind === "email"
    ? `email ${email.email_id}`
    : `notification ${email.notification_id}`;
}

/**
 * One email, asked from the server. It is held only while it is shown and is
 * never stored or logged.
 */
export function useEmail(bridge: Bridge, email: EmailReference): KeptEmail {
  const { away } = useQuiet();
  // Kept with the email it is for, so another one never shows its details.
  const [held, setHeld] = useState<{ key: string; kept: KeptEmail }>();
  // Named by their parts, so a new object for the same email asks nothing.
  const { kind } = email;
  const id = email.kind === "email" ? email.email_id : email.notification_id;
  const key = emailKey(email);
  useEffect(() => {
    const setKept = (kept: KeptEmail) => setHeld({ key, kept });
    let shown = true;
    const ask = () => {
      bridge
        .request("email.get", {
          email:
            kind === "email"
              ? { kind, email_id: id }
              : { kind, notification_id: id },
        })
        .then(
          (answer) => {
            if (!shown) return;
            const body = answer.body as { email?: EmailDetails | null };
            setKept(
              answer.type === "email.email" && body.email ? body.email : "gone",
            );
          },
          // The error may hold the request, so it is not logged.
          () => {
            if (shown) setKept("unreachable");
          },
        );
    };
    setKept("loading");
    ask();
    const stop = bridge.on("session.welcome", ask);
    return () => {
      shown = false;
      stop();
    };
  }, [bridge, kind, id, key]);
  const kept = held?.key === key ? held.kept : "loading";
  // The core drops what is asked while home is away: no answer comes. It is asked
  // again at the next welcome.
  return kept === "loading" && away ? "unreachable" : kept;
}

/** The words shown in place of an email that cannot be shown. */
export const emailWords = {
  loading: "Loading the email…",
  gone: "This email is no longer kept",
  unreachable: "Cannot reach home right now",
} as const;

export function senderOf(email: EmailDetails): string {
  return email.from_display || email.from_address;
}

export function subjectOf(email: EmailDetails): string {
  return email.subject || "(no subject)";
}

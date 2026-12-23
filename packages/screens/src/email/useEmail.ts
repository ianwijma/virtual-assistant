import type { Bridge, EmailDetails, EmailReference } from "@heem/bridge";
import { useEffect, useState } from "react";

/**
 * `gone`: no longer kept, or not for this device. `unreachable`: the server
 * could not be asked.
 */
export type KeptEmail = EmailDetails | "loading" | "gone" | "unreachable";

/**
 * One email, asked from the server. It is held only while it is shown and is
 * never stored or logged.
 */
export function useEmail(bridge: Bridge, email: EmailReference): KeptEmail {
  const [kept, setKept] = useState<KeptEmail>("loading");
  // Named by their parts, so a new object for the same email asks nothing.
  const { kind } = email;
  const id = email.kind === "email" ? email.email_id : email.notification_id;
  useEffect(() => {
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
  }, [bridge, kind, id]);
  return kept;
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

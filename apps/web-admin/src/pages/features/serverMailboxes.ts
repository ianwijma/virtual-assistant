import type {
  BackgroundModelState,
  Bridge,
  EmailMailboxes,
  EmailMailboxSet,
  MailboxSettings,
} from "@heem/bridge";
import { listPeopleOnServer } from "../../setup/firstRun";
import { ask } from "./ask";
import {
  isAnotherMailbox,
  type Mailbox,
  type MailboxDraft,
  type WatchedMailboxes,
} from "./features";
import { PartialSaveError } from "./useDraft";

// The mailboxes of the real server. An app password goes only into the
// `email.mailbox.set` that stores it: never into an error or a kept value.

function mailboxOf(stored: MailboxSettings): Mailbox {
  return {
    mailboxKey: stored.mailbox_id,
    ownerPersonId:
      stored.owner.type === "person" ? stored.owner.person_id : null,
    emailAddress: stored.email_address,
    loginName: stored.login_name,
    imapHost: stored.imap_host,
    imapPort: stored.imap_port,
    smtpHost: stored.smtp_host,
    smtpPort: stored.smtp_port,
    smtpSecurity: stored.smtp_security,
    notificationLevel: stored.notification_level,
    keptForDays: stored.kept_for_days,
    hasAppPassword: stored.has_app_password,
  };
}

/** What the server is sent. Null for the kept time or the password: as stored. */
function settingOf(
  mailbox: Mailbox,
  keptForDays: number | null,
  appPassword: string | null,
): EmailMailboxSet {
  return {
    mailbox_id: mailbox.mailboxKey ?? null,
    owner:
      mailbox.ownerPersonId === null
        ? { type: "household" }
        : { type: "person", person_id: mailbox.ownerPersonId },
    email_address: mailbox.emailAddress,
    imap_host: mailbox.imapHost,
    imap_port: mailbox.imapPort,
    imap_security: "tls",
    smtp_host: mailbox.smtpHost,
    smtp_port: mailbox.smtpPort,
    smtp_security: mailbox.smtpSecurity,
    login_name: mailbox.loginName,
    notification_level: mailbox.notificationLevel,
    kept_for_days: keptForDays,
    app_password: appPassword,
  };
}

const TEXT_FIELDS = [
  "emailAddress",
  "loginName",
  "imapHost",
  "smtpHost",
] as const;

/** The draft without the spaces around what was typed. */
function trimmed(draft: MailboxDraft, saved?: Mailbox): MailboxDraft {
  const next = { ...draft };
  for (const field of TEXT_FIELDS) {
    // What was not edited stays exactly as stored, or it would be a change.
    if (draft[field] !== saved?.[field]) next[field] = draft[field].trim();
  }
  return next;
}

/** Throws one line when the server would refuse the mailbox. */
function check(draft: MailboxDraft, saved?: Mailbox): void {
  const missing = [
    draft.emailAddress === "" && "an email address",
    draft.loginName === "" && "a login name",
    !saved && draft.newAppPassword.trim() === "" && "an app password",
    draft.imapHost === "" && "an incoming server",
    draft.smtpHost === "" && "an outgoing server",
  ].filter((words) => words !== false);
  if (missing.length > 0) {
    throw new Error(`A mailbox needs ${missing.join(", ")}.`);
  }
  for (const port of [draft.imapPort, draft.smtpPort]) {
    if (port < 1 || port > 65_535) {
      throw new Error("A port is a number from 1 to 65535.");
    }
  }
  if (
    saved &&
    isAnotherMailbox(saved, draft) &&
    draft.newAppPassword.trim() === ""
  ) {
    throw new Error("Type the app password again.");
  }
}

export function createMailboxes(bridge: Bridge) {
  // A change answers with the mailboxes only: the rest is as last read.
  let around: Omit<WatchedMailboxes, "mailboxes"> = {
    people: [],
    hasBackgroundModel: false,
  };

  async function send(
    type: "email.mailboxes.list" | "email.mailbox.set" | "email.mailbox.remove",
    body: Parameters<Bridge["request"]>[1],
  ): Promise<Mailbox[]> {
    const answer = await ask(bridge, type, body, "email.mailboxes");
    return (answer as EmailMailboxes).mailboxes.map(mailboxOf);
  }

  const withAround = (mailboxes: Mailbox[]): WatchedMailboxes => ({
    ...around,
    mailboxes,
  });

  return {
    async loadMailboxes(): Promise<WatchedMailboxes> {
      const [mailboxes, people, background] = await Promise.all([
        send("email.mailboxes.list", {}),
        listPeopleOnServer(bridge),
        ask(bridge, "background_model.get", {}, "background_model"),
      ]);
      around = {
        people: people.flatMap(({ id, name }) =>
          id === undefined ? [] : [{ personId: id, personName: name }],
        ),
        hasBackgroundModel: (background as BackgroundModelState).model !== null,
      };
      return withAround(mailboxes);
    },

    async saveMailbox(typed: MailboxDraft, saved?: Mailbox) {
      const draft = trimmed(typed, saved);
      check(draft, saved);
      const before = await send("email.mailboxes.list", {});
      const appPassword = draft.newAppPassword || null;
      if (!saved) {
        const mailboxes = await send(
          "email.mailbox.set",
          settingOf(draft, draft.keptForDays, appPassword),
        );
        const added = mailboxes.find(
          (one) =>
            one.emailAddress === draft.emailAddress &&
            !before.some((old) => old.mailboxKey === one.mailboxKey),
        );
        return {
          watched: withAround(mailboxes),
          mailboxKey: added?.mailboxKey,
        };
      }
      const now = before.find((one) => one.mailboxKey === saved.mailboxKey);
      if (!now || isAnotherMailbox(saved, now)) {
        // The typed password may not be for what the mailbox is now.
        throw new Error(
          "This mailbox was changed in another session. Reload to see it.",
        );
      }
      // What was not edited here is sent as the server has it now.
      const unedited = Object.entries(saved).filter(
        ([field, value]) => draft[field as keyof Mailbox] === value,
      );
      const merged: Mailbox = {
        ...draft,
        ...Object.fromEntries(
          unedited.map(([field]) => [field, now[field as keyof Mailbox]]),
        ),
      };
      const mailboxes = await send(
        "email.mailbox.set",
        settingOf(
          merged,
          draft.keptForDays === saved.keptForDays ? null : draft.keptForDays,
          appPassword,
        ),
      );
      return {
        watched: withAround(mailboxes),
        mailboxKey: saved.mailboxKey,
      };
    },

    async saveHouseholdKeptDays(
      keptForDays: number,
    ): Promise<WatchedMailboxes> {
      let mailboxes = await send("email.mailboxes.list", {});
      const waiting = mailboxes.filter(
        (one) => one.ownerPersonId === null && one.keptForDays !== keptForDays,
      );
      const addresses = (some: Mailbox[]) =>
        some.map((one) => one.emailAddress).join(", ");
      for (const [done, mailbox] of waiting.entries()) {
        try {
          mailboxes = await send(
            "email.mailbox.set",
            settingOf(mailbox, keptForDays, null),
          );
        } catch (error) {
          if (done === 0) throw error;
          const why = error instanceof Error ? error.message : String(error);
          throw new PartialSaveError(
            `Saved: ${addresses(waiting.slice(0, done))}. Not saved: ${addresses(waiting.slice(done))}. ${why}`,
            withAround(mailboxes),
          );
        }
      }
      return withAround(mailboxes);
    },

    async removeMailbox(mailboxKey: string): Promise<WatchedMailboxes> {
      return withAround(
        await send("email.mailbox.remove", { mailbox_id: mailboxKey }),
      );
    },
  };
}

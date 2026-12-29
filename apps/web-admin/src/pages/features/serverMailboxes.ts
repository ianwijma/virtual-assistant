import type {
  Bridge,
  EmailMailboxes,
  EmailMailboxSet,
  EmailSignInOutcome,
  EmailSignInTried,
  MailboxSettings,
  RemovedPeopleListed,
} from "@heem/bridge";
import { unlessLost } from "../../models/modelStates";
import { listPeopleOnServer } from "../../setup/firstRun";
import { canDoBackgroundWork, createServerAiProvidersApi } from "../ai/api";
import { nameOf } from "../member/memberCalls";
import { ask } from "./ask";
import {
  isAnotherMailbox,
  type Mailbox,
  type MailboxDraft,
  trimmed,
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

/**
 * Who the mailboxes belong to or can belong to. `people.list` leaves out
 * removed people, whose mailboxes stay.
 */
async function peopleFor(
  bridge: Bridge,
  mailboxes: Mailbox[],
): Promise<WatchedMailboxes["people"]> {
  const listed = await listPeopleOnServer(bridge);
  const people: WatchedMailboxes["people"] = listed.flatMap(
    ({ id, name, email, savedName }) =>
      id === undefined
        ? []
        : [
            {
              personId: id,
              personName: name,
              email,
              notificationName: savedName,
            },
          ],
  );
  const unlisted = mailboxes.some(
    (mailbox) =>
      mailbox.ownerPersonId !== null &&
      !people.some((one) => one.personId === mailbox.ownerPersonId),
  );
  if (!unlisted) return people;
  // Only asked when needed: the server logs the reading of each removed person.
  const removed = (await ask(
    bridge,
    "people.list_removed",
    {},
    "people.removed_list",
  )) as RemovedPeopleListed;
  return [
    ...people,
    ...removed.people.map((one) => ({
      personId: one.person,
      personName: nameOf(one),
      email: one.email,
      notificationName: one.name,
      removed: true,
    })),
  ];
}

/** Longer than the server gives two mail servers to answer. */
const TRY_WAIT_MS = 30_000;

/** `connection`: the bridge without the limit on how long an answer takes. */
export function createMailboxes(bridge: Bridge, connection: Bridge) {
  // A change answers with the mailboxes only: the rest is as last read.
  let around: Omit<WatchedMailboxes, "mailboxes"> = {
    people: [],
    backgroundModel: null,
  };
  const aiProviders = createServerAiProvidersApi(bridge);

  /** The model for background work, with its provider's name and state. */
  async function loadBackgroundModel() {
    const model = await aiProviders.backgroundModel();
    if (model === null) return null;
    const provider = (await aiProviders.list()).find(
      (one) => one.providerName === model.providerName,
    );
    return {
      providerTitle: provider?.title ?? model.providerName,
      modelName: model.modelName,
      providerAskable: canDoBackgroundWork(provider),
    };
  }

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
      const [mailboxes, backgroundModel] = await Promise.all([
        send("email.mailboxes.list", {}),
        loadBackgroundModel(),
      ]);
      around = {
        people: await peopleFor(bridge, mailboxes),
        backgroundModel,
      };
      return withAround(mailboxes);
    },

    async tryMailSignIn(typed: MailboxDraft): Promise<EmailSignInOutcome> {
      const draft = trimmed(typed);
      check(draft);
      const tried = await unlessLost(
        connection,
        () =>
          ask(
            connection,
            "email.sign_in.try",
            {
              imap_host: draft.imapHost,
              imap_port: draft.imapPort,
              imap_security: "tls",
              smtp_host: draft.smtpHost,
              smtp_port: draft.smtpPort,
              smtp_security: draft.smtpSecurity,
              login_name: draft.loginName,
              app_password: draft.newAppPassword,
            },
            "email.sign_in.tried",
          ),
        TRY_WAIT_MS,
      );
      return (tried as EmailSignInTried).outcome;
    },

    async saveMailbox(typed: MailboxDraft, saved?: Mailbox) {
      const draft = trimmed(typed, saved);
      check(draft, saved);
      const before = await send("email.mailboxes.list", {});
      const appPassword = draft.newAppPassword.trim()
        ? draft.newAppPassword
        : null;
      if (!saved) {
        // The answer to an earlier save can be lost after the server stored it.
        if (before.some((one) => !isAnotherMailbox(one, draft))) {
          throw new Error("This mailbox is already watched. Reload to see it.");
        }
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
      const done: Mailbox[] = [];
      for (const [index, { mailboxKey }] of waiting.entries()) {
        // As the last answer has it: another admin may have changed it since.
        const mailbox = mailboxes.find((one) => one.mailboxKey === mailboxKey);
        // Gone, or no longer a household mailbox.
        if (!mailbox || mailbox.ownerPersonId !== null) continue;
        try {
          mailboxes = await send(
            "email.mailbox.set",
            settingOf(mailbox, keptForDays, null),
          );
          done.push(mailbox);
        } catch (error) {
          if (done.length === 0) throw error;
          const why = error instanceof Error ? error.message : String(error);
          throw new PartialSaveError(
            `Saved: ${addresses(done)}. Not saved: ${addresses(waiting.slice(index))}. ${why}`,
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

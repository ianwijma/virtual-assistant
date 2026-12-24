import type { Bridge, EmailMailboxSet, MailboxSettings } from "@heem/bridge";
import { expect, it } from "vitest";
import type { Mailbox, MailboxDraft } from "./features";
import { createServerFeaturesInterface } from "./index";
import { PartialSaveError } from "./useDraft";

const stored = (
  mailbox_id: string,
  change: Partial<MailboxSettings> = {},
): MailboxSettings => ({
  mailbox_id,
  owner: { type: "household" },
  email_address: `${mailbox_id}@home.example`,
  imap_host: "imap.home.example",
  imap_port: 993,
  imap_security: "tls",
  smtp_host: "smtp.home.example",
  smtp_port: 465,
  smtp_security: "tls",
  login_name: `${mailbox_id}@home.example`,
  notification_level: "least",
  kept_for_days: 7,
  has_app_password: true,
  ...change,
});

/** A server that keeps mailboxes, and refuses a change of those in `refuses`. */
function mailServer(mailboxes: MailboxSettings[], refuses: string[] = []) {
  const sets: EmailMailboxSet[] = [];
  /** What happens on the server right after the next change. */
  let meanwhile: (() => void) | undefined;
  const list = () => ({ type: "email.mailboxes", body: { mailboxes } });
  const bridge = {
    async request(type: string, body: unknown) {
      if (type === "people.list") {
        return { type: "people.listed", body: { people: [] } };
      }
      if (type === "people.household_read") {
        return { type: "people.household", body: { people: [] } };
      }
      if (type === "people.list_removed") {
        const robin = { person: "p9", email: "r@home.example", name: "Robin" };
        return { type: "people.removed_list", body: { people: [robin] } };
      }
      if (type === "background_model.get") {
        return { type: "background_model", body: { model: null } };
      }
      if (type === "email.mailbox.set") {
        const set = body as EmailMailboxSet;
        sets.push(set);
        if (set.mailbox_id && refuses.includes(set.mailbox_id)) {
          return { type: "admin.refused", body: { reason: "service_failed" } };
        }
        const { app_password, kept_for_days, mailbox_id, ...rest } = set;
        const old = mailboxes.find((one) => one.mailbox_id === mailbox_id);
        const next: MailboxSettings = {
          ...rest,
          mailbox_id: mailbox_id ?? "added",
          kept_for_days: kept_for_days ?? old?.kept_for_days ?? 7,
          has_app_password: app_password !== null || !!old?.has_app_password,
        };
        mailboxes = old
          ? mailboxes.map((one) => (one === old ? next : one))
          : [...mailboxes, next];
        meanwhile?.();
        meanwhile = undefined;
      }
      return list();
    },
  } as unknown as Bridge;
  return {
    features: createServerFeaturesInterface(bridge),
    sets,
    /** A change another admin makes. */
    change: (next: MailboxSettings[]) => {
      mailboxes = next;
    },
    afterNextSet: (change: () => void) => {
      meanwhile = change;
    },
  };
}

it("all household mailboxes: each is sent as it is by then, and one that is gone is not", async () => {
  const server = mailServer([
    stored("family"),
    stored("bills"),
    stored("club"),
  ]);
  server.afterNextSet(() =>
    server.change([
      stored("family", { kept_for_days: 30 }),
      stored("bills", { smtp_port: 587 }),
    ]),
  );
  await server.features.saveHouseholdKeptDays(30);
  expect(server.sets).toMatchObject([
    { mailbox_id: "family" },
    { mailbox_id: "bills", smtp_port: 587 },
  ]);
  expect(server.sets).toHaveLength(2);
});

it("a removed person's mailbox has their name, and stays theirs", async () => {
  const owner = { type: "person", person_id: "p9" } as const;
  const server = mailServer([stored("robin", { owner })]);
  expect((await server.features.loadMailboxes()).people).toMatchObject([
    { personId: "p9", personName: "Robin", removed: true },
  ]);
  await (await edit(server, { smtpPort: 587 }))();
  expect(server.sets).toMatchObject([{ owner }]);
});

async function edit(
  server: ReturnType<typeof mailServer>,
  change: Partial<MailboxDraft>,
) {
  const saved = (await server.features.loadMailboxes()).mailboxes[0] as Mailbox;
  const draft = { ...saved, newAppPassword: "", ...change };
  return () => server.features.saveMailbox(draft, saved);
}

it("a save without a typed password keeps the stored one, and an odd kept time", async () => {
  const server = mailServer([stored("bills", { kept_for_days: 14 })]);
  const { watched } = await (await edit(server, { smtpPort: 587 }))();
  expect(server.sets).toMatchObject([
    { smtp_port: 587, app_password: null, kept_for_days: null },
  ]);
  expect(watched.mailboxes[0]).toMatchObject({
    keptForDays: 14,
    hasAppPassword: true,
  });
});

it("a typed password replaces the stored one and is not given back", async () => {
  const server = mailServer([stored("bills")]);
  const answer = await (await edit(server, { newAppPassword: "abcd efgh" }))();
  expect(server.sets[0]?.app_password).toBe("abcd efgh");
  expect(JSON.stringify(answer)).not.toContain("abcd efgh");
});

it("another account needs the password again, and nothing is sent without it", async () => {
  const server = mailServer([stored("bills")]);
  const moved = { emailAddress: "bills@new.example" };
  await expect((await edit(server, moved))()).rejects.toThrow(
    "Type the app password again.",
  );
  expect(server.sets).toEqual([]);
  await (await edit(server, { ...moved, newAppPassword: "abcd" }))();
  expect(server.sets).toMatchObject([
    { email_address: "bills@new.example", app_password: "abcd" },
  ]);
});

it("a space after the stored address is no other account", async () => {
  const server = mailServer([stored("bills")]);
  await (await edit(server, { emailAddress: "bills@home.example " }))();
  expect(server.sets[0]?.email_address).toBe("bills@home.example");
});

it("another admin's change stays, and another account since then stops the save", async () => {
  const server = mailServer([stored("bills")]);
  const save = await edit(server, { newAppPassword: "abcd" });
  server.change([stored("bills", { smtp_port: 587, kept_for_days: 30 })]);
  await save();
  expect(server.sets).toMatchObject([{ smtp_port: 587, kept_for_days: null }]);

  server.change([stored("bills", { imap_host: "imap.new.example" })]);
  await expect(save()).rejects.toThrow("changed in another session");
  expect(server.sets).toHaveLength(1);
});

it("a new mailbox is added with its password, and says what is missing", async () => {
  const server = mailServer([stored("bills")]);
  const [bills] = (await server.features.loadMailboxes()).mailboxes;
  const draft: MailboxDraft = {
    ...(bills as Mailbox),
    mailboxKey: undefined,
    emailAddress: " family@home.example",
    newAppPassword: "",
  };
  await expect(server.features.saveMailbox(draft)).rejects.toThrow(
    "A mailbox needs an app password.",
  );
  const { mailboxKey } = await server.features.saveMailbox({
    ...draft,
    newAppPassword: "abcd",
  });
  expect(mailboxKey).toBe("added");
  expect(server.sets).toMatchObject([
    {
      mailbox_id: null,
      email_address: "family@home.example",
      kept_for_days: 7,
      app_password: "abcd",
    },
  ]);
});

it("a mailbox that is already watched is not added again", async () => {
  const server = mailServer([stored("bills")]);
  const [bills] = (await server.features.loadMailboxes()).mailboxes;
  // As the draft stays when the answer to its first save was lost.
  const draft: MailboxDraft = {
    ...(bills as Mailbox),
    mailboxKey: undefined,
    newAppPassword: "abcd",
  };
  await expect(server.features.saveMailbox(draft)).rejects.toThrow(
    "This mailbox is already watched. Reload to see it.",
  );
  expect(server.sets).toEqual([]);
});

it("all household mailboxes: one save each, and a failure midway says what is left", async () => {
  const mailboxes = [
    stored("family"),
    stored("alex", { owner: { type: "person", person_id: "p1" } }),
    stored("bills", { kept_for_days: 90 }),
    stored("club"),
  ];
  const server = mailServer(mailboxes, ["bills"]);
  const failure = await server.features
    .saveHouseholdKeptDays(30)
    .catch((error: unknown) => error);
  expect(failure).toBeInstanceOf(PartialSaveError);
  const { message, stored: now } = failure as PartialSaveError<{
    mailboxes: Mailbox[];
  }>;
  expect(message).toBe(
    "Saved: family@home.example. Not saved: bills@home.example, club@home.example. The server could not do this. Try again.",
  );
  expect(now.mailboxes.map((one) => one.keptForDays)).toEqual([30, 7, 90, 7]);

  // The next try sends only what is left, and never a password.
  const again = mailServer(mailboxes);
  await again.features.saveHouseholdKeptDays(7);
  expect(again.sets).toMatchObject([
    { mailbox_id: "bills", kept_for_days: 7, app_password: null },
  ]);
});

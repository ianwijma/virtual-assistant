import { House, Trash } from "@heem/assets/icons";
import type { EmailNotificationLevel, SmtpSecurity } from "@heem/bridge";
import {
  Avatar,
  Banner,
  Button,
  Chip,
  DangerSection,
  EmptyLine,
  Field,
  Icon,
  IconBox,
  ListColumn,
  Row,
  Segmented,
  Select,
  SettingsField,
  SettingsGrid,
  SettingsGroup,
  SettingsLine,
  Surface,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { NEW_ITEM } from "../../address";
import { PHONE_QUERY, useMedia } from "../../frame/useMedia";
import {
  GMAIL,
  GmailSteps,
  gmailRefusal,
  passwordToSend,
} from "../../mail/gmail";
import { keptFormAfter } from "../../typed/keptTyped";
import { useOpenItem } from "../../useOpenItem";
import { emailTextLine, NO_BACKGROUND_MODEL } from "../ai/api";
import { nameAndEmail } from "../member/memberCalls";
import {
  FeaturePage,
  type PageProps,
  useLeaveGuard,
  type ViewProps,
} from "./FeaturePage";
import {
  type FeaturesInterface,
  isAnotherMailbox,
  type Mailbox,
  type MailboxDraft,
  trimmed,
  type WatchedMailboxes,
} from "./features";
import { type DraftState, PartialSaveError, useDraft } from "./useDraft";

const KEPT_OPTIONS = [
  { value: "1", label: "1 day" },
  { value: "7", label: "1 week" },
  { value: "30", label: "1 month" },
  { value: "90", label: "3 months" },
];

/** "1 week", or "14 days" for a stored time that is not one of the choices. */
function keptWords(days: number): string {
  return (
    KEPT_OPTIONS.find((one) => one.value === String(days))?.label ??
    `${days} days`
  );
}

/** The four choices, and the stored time when it is another one. */
function keptOptionsWith(days: number | null | undefined) {
  return days == null || KEPT_OPTIONS.some((one) => one.value === String(days))
    ? KEPT_OPTIONS
    : [...KEPT_OPTIONS, { value: String(days), label: keptWords(days) }].sort(
        (first, second) => Number(first.value) - Number(second.value),
      );
}

/** Whether keeping `days` removes emails of at least one household mailbox. */
function shortensHousehold(mailboxes: Mailbox[], days: number): boolean {
  return mailboxes.some(
    (one) => one.ownerPersonId === null && one.keptForDays > days,
  );
}

const CHANGED_ELSEWHERE =
  "Someone else changed this. Read the warning, then save again.";

const LEVEL_OPTIONS = [
  { value: "least", label: "Least" },
  { value: "title", label: "With title" },
  { value: "summary", label: "With summary" },
];

/** `name`: what the server calls the owner. None: it names nobody. */
function levelHint(level: EmailNotificationLevel, name?: string): string {
  if (level === "least") {
    return name
      ? `“${name}, you have a new email”.`
      : "“You have a new email”.";
  }
  return level === "title"
    ? "Who it is from and the subject."
    : "A summary of the text, made by AI.";
}

const SECURITY_OPTIONS = [
  { value: "tls", label: "TLS" },
  { value: "starttls", label: "STARTTLS" },
];

/** Stands for the household where a person's id would be. */
const HOUSEHOLD = "household";

const NEW_MAILBOX: MailboxDraft = {
  ownerPersonId: null,
  emailAddress: "",
  loginName: "",
  imapHost: "",
  imapPort: 993,
  smtpHost: "",
  smtpPort: 465,
  smtpSecurity: "tls",
  notificationLevel: "least",
  keptForDays: 7,
  hasAppPassword: false,
  newAppPassword: "",
};

/** What "Use Gmail" fills in. */
function serversOf({
  imapHost,
  imapPort,
  smtpHost,
  smtpPort,
  smtpSecurity,
}: MailboxDraft) {
  return { imapHost, imapPort, smtpHost, smtpPort, smtpSecurity };
}

/**
 * A new mailbox of Gmail, made with "Use Gmail": only the address and the app
 * password are asked. It is told by what is filled in, so it holds after a
 * reload of the page too. Whoever types these servers with a login name of
 * their own keeps every field.
 */
function isShortGmail(draft: EmailDraft): boolean {
  return (
    !("householdKeptForDays" in draft) &&
    draft.mailboxKey === undefined &&
    draft.imapHost === GMAIL.incoming.host &&
    draft.smtpHost === GMAIL.outgoing.host &&
    draft.loginName === ""
  );
}

/** The help under the fields of a new mailbox. */
const HINTS = {
  password: "Some providers want an app password here.",
  server: "See the help pages of your mail provider.",
};

/** The few fields of a new Gmail mailbox, and the button that tries them. */
function ShortGmail({
  draft,
  onChange,
  people,
  passwordLost,
  isConnecting,
  onConnect,
  onUseOther,
}: ViewProps<MailboxDraft> & {
  people: WatchedMailboxes["people"];
  passwordLost: boolean;
  isConnecting: boolean;
  onConnect: () => void;
  onUseOther: () => void;
}) {
  return (
    <SettingsGroup heading="Gmail">
      <SettingsLine>
        <GmailSteps passwordField="App password" onUseOther={onUseOther} />
      </SettingsLine>
      <SettingsLine>
        <OwnerSelect
          draft={draft}
          onChange={onChange}
          people={people}
          disabled={isConnecting}
        />
        <Field
          label="Gmail address"
          disabled={isConnecting}
          placeholder="name@gmail.com"
          autoComplete="off"
          spellCheck={false}
          value={draft.emailAddress}
          onValueChange={(emailAddress) => onChange({ ...draft, emailAddress })}
        />
        <Field
          label="App password"
          type="password"
          disabled={isConnecting}
          autoComplete="new-password"
          placeholder="The 16 letters from Google"
          message={
            passwordLost && draft.newAppPassword.trim() === ""
              ? "Type the app password again."
              : undefined
          }
          value={draft.newAppPassword}
          onValueChange={(newAppPassword) =>
            onChange({ ...draft, newAppPassword })
          }
        />
        <Button
          kind="primary"
          block
          waiting={isConnecting}
          disabled={
            draft.emailAddress.trim() === "" ||
            draft.newAppPassword.trim() === ""
          }
          onClick={onConnect}
        >
          Connect
        </Button>
      </SettingsLine>
    </SettingsGroup>
  );
}

/** A person here: two may have the same name. */
const personWords = (one: WatchedMailboxes["people"][number]) =>
  nameAndEmail({ name: one.notificationName, email: one.email });

function ownerName(people: WatchedMailboxes["people"], id: string | null) {
  if (id === null) return "Household";
  const owner = people.find((one) => one.personId === id);
  return owner ? personWords(owner) : "Removed person";
}

/** Who "Belongs to" offers: a removed person only for what is already theirs. */
function ownerOptions(
  people: WatchedMailboxes["people"],
  savedId?: string | null,
  draftId?: string | null,
) {
  const options = people
    .filter((one) => !one.removed || one.personId === savedId)
    .map((one) => ({ value: one.personId, label: personWords(one) }));
  for (const id of new Set([savedId, draftId])) {
    if (id != null && !options.some((one) => one.value === id)) {
      options.push({ value: id, label: ownerName(people, id) });
    }
  }
  return [{ value: HOUSEHOLD, label: "Household" }, ...options];
}

/** Whose the mailbox is. */
function OwnerSelect({
  draft,
  onChange,
  people,
  saved,
  disabled,
}: ViewProps<MailboxDraft> & {
  people: WatchedMailboxes["people"];
  saved?: Mailbox;
  /**
   * A save is on its way. Said here too: the list of a choice that is open
   * lies outside the form, and stays open when only the form is disabled.
   */
  disabled: boolean;
}) {
  return (
    <Select
      label="Belongs to"
      disabled={disabled}
      changed={
        saved !== undefined && saved.ownerPersonId !== draft.ownerPersonId
      }
      options={ownerOptions(people, saved?.ownerPersonId, draft.ownerPersonId)}
      value={draft.ownerPersonId ?? HOUSEHOLD}
      onValueChange={(value) =>
        onChange({
          ...draft,
          ownerPersonId: value === HOUSEHOLD ? null : value,
        })
      }
    />
  );
}

/** One mailbox: its account, its servers, and what happens with a new email. */
export function MailboxView({
  draft,
  saved,
  onChange,
  people,
  backgroundModel,
  onRemove,
  removing = false,
  passwordLost = false,
  isConnecting = false,
  onConnect,
  isConnected = false,
}: ViewProps<MailboxDraft> & {
  /** What was typed is being saved, and a new Gmail account is tried first. */
  isConnecting?: boolean;
  /** Tries the Gmail account that was typed, and saves it when it works. */
  onConnect?: () => void;
  /** It was tried and saved just now. */
  isConnected?: boolean;
  /** An app password was typed before the browser loaded the page again. */
  passwordLost?: boolean;
  /** What the server holds. None: the mailbox is being added. */
  saved?: Mailbox;
  people: WatchedMailboxes["people"];
  backgroundModel: WatchedMailboxes["backgroundModel"];
  /** Removing a mailbox acts at once: it is not an edit of the draft. */
  onRemove?: () => void;
  removing?: boolean;
}) {
  const another =
    saved !== undefined && isAnotherMailbox(saved, trimmed(draft, saved));
  const changed = (field: keyof Mailbox) =>
    saved !== undefined && saved[field] !== draft[field];
  /** The props of a text field that edits `field`. */
  const text = (
    field: "emailAddress" | "loginName" | "imapHost" | "smtpHost",
  ) => ({
    value: draft[field],
    changed: changed(field),
    autoComplete: "off",
    spellCheck: false,
    onValueChange: (value: string) => onChange({ ...draft, [field]: value }),
  });
  const port = (field: "imapPort" | "smtpPort") => ({
    type: "number" as const,
    value: draft[field] === 0 ? "" : String(draft[field]),
    changed: changed(field),
    onValueChange: (value: string) =>
      onChange({ ...draft, [field]: Number(value.replace(/\D/g, "")) }),
  });
  // What was typed before "Use Gmail", for the way back.
  const beforeGmail = useRef<MailboxDraft>(undefined);
  // A mailbox that is there already needs no help to be made.
  const hints = saved ? undefined : HINTS;
  if (isShortGmail(draft)) {
    return (
      <ShortGmail
        draft={draft}
        onChange={onChange}
        people={people}
        passwordLost={passwordLost}
        isConnecting={isConnecting}
        onConnect={() => onConnect?.()}
        onUseOther={() => {
          const before = beforeGmail.current ?? NEW_MAILBOX;
          onChange({
            ...draft,
            ...serversOf(before),
            loginName: before.loginName,
          });
          beforeGmail.current = undefined;
        }}
      />
    );
  }
  return (
    <>
      {isConnected ? (
        <Surface>
          <Row
            title={draft.emailAddress}
            description="Heem can read and send."
            end={
              <Chip kind="success" dot>
                Connected
              </Chip>
            }
          />
        </Surface>
      ) : null}
      <SettingsGroup heading="Mailbox">
        {saved ? null : (
          <SettingsLine>
            <Button
              block
              onClick={() => {
                beforeGmail.current = draft;
                onChange({
                  ...draft,
                  imapHost: GMAIL.incoming.host,
                  imapPort: GMAIL.incoming.port,
                  smtpHost: GMAIL.outgoing.host,
                  smtpPort: GMAIL.outgoing.port,
                  smtpSecurity: "tls",
                  loginName: "",
                });
              }}
            >
              Use Gmail
            </Button>
          </SettingsLine>
        )}
        {another ? (
          <SettingsLine>
            <Banner kind="warning">
              Saving treats this as a new mailbox: the emails kept for it are
              deleted.
            </Banner>
          </SettingsLine>
        ) : null}
        <SettingsGrid>
          <OwnerSelect
            draft={draft}
            onChange={onChange}
            people={people}
            saved={saved}
            disabled={isConnecting}
          />
          <Field
            label="Email address"
            placeholder="name@example.com"
            {...text("emailAddress")}
          />
          <Field
            label="Login name"
            placeholder="Often the email address"
            {...text("loginName")}
          />
          <Field
            label="App password"
            hint={hints?.password}
            type="password"
            autoComplete="new-password"
            placeholder={
              saved?.hasAppPassword && !another
                ? "Kept. Type a new one."
                : "Paste the app password"
            }
            changed={saved !== undefined && draft.newAppPassword !== ""}
            message={
              (another || passwordLost) && draft.newAppPassword.trim() === ""
                ? "Type the app password again."
                : undefined
            }
            value={draft.newAppPassword}
            onValueChange={(newAppPassword) =>
              onChange({ ...draft, newAppPassword })
            }
          />
        </SettingsGrid>
      </SettingsGroup>
      <SettingsGroup heading="Incoming mail (IMAP)">
        <SettingsGrid>
          <Field
            label="Server"
            hint={hints?.server}
            placeholder="imap.example.com"
            {...text("imapHost")}
          />
          <Field
            label="Port"
            hint="Always encrypted (TLS)."
            {...port("imapPort")}
          />
        </SettingsGrid>
      </SettingsGroup>
      <SettingsGroup heading="Outgoing mail (SMTP)">
        <SettingsGrid>
          <Field
            label="Server"
            hint={hints?.server}
            placeholder="smtp.example.com"
            {...text("smtpHost")}
          />
          <Field label="Port" {...port("smtpPort")} />
        </SettingsGrid>
        <SettingsLine>
          <SettingsField label="Security" changed={changed("smtpSecurity")}>
            <div>
              <Segmented
                aria-label="Security"
                options={SECURITY_OPTIONS}
                value={draft.smtpSecurity}
                onValueChange={(value) =>
                  onChange({ ...draft, smtpSecurity: value as SmtpSecurity })
                }
              />
            </div>
          </SettingsField>
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup heading="New emails">
        <SettingsLine>
          <SettingsField
            label="Notification shows"
            changed={changed("notificationLevel")}
          >
            {draft.ownerPersonId === null ? (
              <span className="type-body">
                Only “New email”, for every household mailbox.
              </span>
            ) : (
              <>
                <div>
                  <Segmented
                    aria-label="Notification shows"
                    options={LEVEL_OPTIONS}
                    value={draft.notificationLevel}
                    onValueChange={(value) =>
                      onChange({
                        ...draft,
                        notificationLevel: value as EmailNotificationLevel,
                      })
                    }
                  />
                </div>
                <span className="type-label text-text-2">
                  {levelHint(
                    draft.notificationLevel,
                    people.find((one) => one.personId === draft.ownerPersonId)
                      ?.notificationName,
                  )}
                </span>
              </>
            )}
          </SettingsField>
          {draft.ownerPersonId !== null &&
          draft.notificationLevel === "summary" &&
          !backgroundModel?.providerAskable ? (
            <Banner kind="warning">
              {backgroundModel
                ? "The model for background work cannot be used now, so only the subject is shown."
                : "No model for background work is set, so only the subject is shown."}
            </Banner>
          ) : null}
        </SettingsLine>
        <SettingsLine>
          <Select
            label="Keep emails for"
            changed={changed("keptForDays")}
            options={keptOptionsWith(saved?.keptForDays)}
            value={String(draft.keptForDays)}
            onValueChange={(value) =>
              onChange({ ...draft, keptForDays: Number(value) })
            }
          />
          {/* Another mailbox deletes every kept email: that warning says more. */}
          {saved && !another && draft.keptForDays < saved.keptForDays ? (
            <Banner kind="warning">
              {`Saving removes the emails kept for longer than ${keptWords(draft.keptForDays)}. They stay in the mailbox at the mail provider.`}
            </Banner>
          ) : null}
        </SettingsLine>
      </SettingsGroup>
      {saved ? (
        <DangerSection
          actions={[
            {
              id: "remove",
              icon: <Icon icon={Trash} />,
              title: "Remove this mailbox",
              summary: "Heem stops watching it.",
              consequence:
                "Its app password and the emails Heem kept are deleted. The emails at your mail provider stay.",
              word: "Remove",
              status: removing ? "working" : undefined,
            },
          ]}
          onConfirm={onRemove}
        />
      ) : null}
    </>
  );
}

/** What is edited before a mailbox is chosen. Null: it differs per mailbox. */
type HouseholdKept = { householdKeptForDays: number | null };

function householdKeptOf({ mailboxes }: WatchedMailboxes): HouseholdKept {
  const days = new Set(
    mailboxes
      .filter((one) => one.ownerPersonId === null)
      .map((one) => one.keptForDays),
  );
  const [first] = days;
  return {
    householdKeptForDays: days.size === 1 && first !== undefined ? first : null,
  };
}

/** How the model for background work stands. It is set on the AI providers page. */
function BackgroundModelStatus({
  model,
  onOpen,
}: {
  model: WatchedMailboxes["backgroundModel"];
  onOpen: () => void;
}) {
  return (
    <SettingsGroup heading="Summaries and login codes">
      <Row
        title="Model for background work"
        description={
          model ? (
            <span className="flex flex-col whitespace-normal">
              <span>
                {model.providerTitle} · {model.modelName}
              </span>
              <span>
                {emailTextLine(model.providerTitle, model.providerAskable)}
              </span>
            </span>
          ) : (
            NO_BACKGROUND_MODEL
          )
        }
        wrapDescription
        end={
          <Button size="small" onClick={onOpen}>
            {model ? "Change" : "Set a model"}
          </Button>
        }
      />
    </SettingsGroup>
  );
}

/** The kept time of every household mailbox at once (decision 1696). */
function HouseholdKeptGroup({
  draft,
  saved,
  onChange,
  mailboxes,
}: ViewProps<HouseholdKept> & {
  saved: HouseholdKept;
  mailboxes: Mailbox[];
}) {
  const days = draft.householdKeptForDays;
  return (
    <SettingsGroup heading="Household mailboxes">
      <SettingsLine>
        <Select
          label="Keep emails, in all household mailboxes"
          hint="Choosing a time sets it on every household mailbox."
          placeholder="Differs per mailbox"
          changed={days !== saved.householdKeptForDays}
          options={keptOptionsWith(saved.householdKeptForDays)}
          value={days === null ? "" : String(days)}
          onValueChange={(value) =>
            onChange({ householdKeptForDays: Number(value) })
          }
        />
        {days !== null && shortensHousehold(mailboxes, days) ? (
          <Banner kind="warning">
            {`Saving removes the emails kept for longer than ${keptWords(days)}, in all household mailboxes. They stay in the mailboxes at the mail provider.`}
          </Banner>
        ) : null}
      </SettingsLine>
    </SettingsGroup>
  );
}

function MailboxColumn({
  watched,
  chosenKey,
  onChoose,
  onAdd,
  className,
}: {
  watched: WatchedMailboxes;
  chosenKey?: string;
  onChoose: (mailboxKey: string) => void;
  onAdd: () => void;
  className?: string;
}) {
  const items = (household: boolean) =>
    watched.mailboxes
      .filter((one) => (one.ownerPersonId === null) === household)
      .map((one) => {
        const owner = ownerName(watched.people, one.ownerPersonId);
        const words = household ? `Kept ${keptWords(one.keptForDays)}` : owner;
        return {
          id: one.mailboxKey ?? "",
          title: one.emailAddress,
          description: one.hasAppPassword
            ? words
            : `No app password · ${owner}`,
          lead: household ? (
            <IconBox>
              <Icon icon={House} small />
            </IconBox>
          ) : (
            <Avatar name={owner}>{owner.slice(0, 1).toUpperCase()}</Avatar>
          ),
        };
      });
  return (
    <ListColumn
      className={className}
      title="Mailboxes"
      groups={[
        { id: "household", label: "Household", items: items(true) },
        { id: "people", label: "People", items: items(false) },
      ].filter((group) => group.items.length > 0)}
      selectedId={chosenKey}
      onSelect={onChoose}
      addLabel="Add a mailbox"
      onAdd={onAdd}
      emptyLine="No mailbox yet."
    />
  );
}

/** Stands for the mailbox that is being added where a key would be. */
const ADDING = NEW_ITEM;

const FORM_NAME = "features/email/";

type EmailDraft = MailboxDraft | HouseholdKept;

/** The mailboxes, and one mailbox or the household's kept time. */
export function EmailPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges, innerBack, askToLeave } = props;
  const { onOpenAiProviders } = props;
  const phone = useMedia(PHONE_QUERY);
  // The list is what the server last gave: it is not part of the draft.
  const [watched, setWatched] = useState<WatchedMailboxes>();
  // A mailbox's key, or `ADDING`. None: the page before a mailbox is chosen.
  // After a reload the one with unsaved changes is open again.
  const [chosen, setChosen] = useOpenItem(
    props,
    () => keptFormAfter(FORM_NAME) || undefined,
  );
  const [removingKey, setRemovingKey] = useState<string>();
  // The Gmail mailbox that was tried and added just now.
  const [connectedKey, setConnectedKey] = useState<string>();

  /** What the page edits, out of what the server holds. */
  const editedIn = (next: WatchedMailboxes, key = chosen): EmailDraft => {
    if (key === undefined) return householdKeptOf(next);
    if (key === ADDING) return NEW_MAILBOX;
    const mailbox = next.mailboxes.find((one) => one.mailboxKey === key);
    if (!mailbox) throw new Error("The server did not find this mailbox.");
    return { ...mailbox, newAppPassword: "" };
  };

  async function save(draft: EmailDraft): Promise<EmailDraft> {
    if ("householdKeptForDays" in draft) {
      const { householdKeptForDays } = draft;
      if (householdKeptForDays === null) return draft;
      // No warning was shown, but another admin may have chosen a longer time
      // since the page was read: show it first.
      const shown = watched?.mailboxes ?? [];
      if (!shortensHousehold(shown, householdKeptForDays)) {
        const now = await features.loadMailboxes();
        if (shortensHousehold(now.mailboxes, householdKeptForDays)) {
          setWatched(now);
          throw new PartialSaveError<EmailDraft>(
            CHANGED_ELSEWHERE,
            householdKeptOf(now),
          );
        }
      }
      try {
        const next = await features.saveHouseholdKeptDays(householdKeptForDays);
        setWatched(next);
        return householdKeptOf(next);
      } catch (error) {
        if (!(error instanceof PartialSaveError)) throw error;
        // A part is stored: the list shows it, and the choice stays unsaved.
        setWatched(error.stored);
        throw new PartialSaveError<EmailDraft>(
          error.message,
          householdKeptOf(error.stored),
          draft,
        );
      }
    }
    const saved =
      draft.mailboxKey === undefined
        ? undefined
        : (state.saved as MailboxDraft);
    // The same for one mailbox. Only a longer choice can remove emails here
    // without a warning: an unchanged time is not sent.
    if (
      saved &&
      draft.keptForDays > saved.keptForDays &&
      !isAnotherMailbox(saved, trimmed(draft, saved))
    ) {
      const now = await features.loadMailboxes();
      const kept = now.mailboxes.find(
        (one) => one.mailboxKey === draft.mailboxKey,
      )?.keptForDays;
      if (kept !== undefined && draft.keptForDays < kept) {
        setWatched(now);
        throw new PartialSaveError<EmailDraft>(CHANGED_ELSEWHERE, {
          ...saved,
          keptForDays: kept,
        });
      }
    }
    const typed = {
      ...draft,
      newAppPassword: passwordToSend(draft.imapHost, draft.newAppPassword),
    };
    const isGmail = isShortGmail(draft);
    if (isGmail) {
      typed.loginName = draft.emailAddress;
      const outcome = await features.tryMailSignIn(typed);
      if (outcome !== "works") {
        throw new Error(
          outcome === "refused"
            ? gmailRefusal(typed.newAppPassword)
            : "Gmail cannot be reached now. Nothing is saved. Try again.",
        );
      }
    }
    const { watched: next, mailboxKey } = await features.saveMailbox(
      typed,
      saved,
    );
    setWatched(next);
    if (draft.mailboxKey === undefined) {
      if (isGmail) setConnectedKey(mailboxKey);
      // The page of what was added opens, unless the person went elsewhere.
      setChosen((now) => (now === ADDING ? mailboxKey : now));
      // Nothing of what was typed is kept.
      return NEW_MAILBOX;
    }
    return editedIn(next, mailboxKey);
  }

  const state: DraftState<EmailDraft> = useDraft<EmailDraft>(
    async () => {
      const next = await features.loadMailboxes();
      setWatched(next);
      if (
        chosen !== undefined &&
        chosen !== ADDING &&
        !next.mailboxes.some((one) => one.mailboxKey === chosen)
      ) {
        // Removed elsewhere, while unsaved changes of it were kept.
        setChosen(undefined);
        return householdKeptOf(next);
      }
      return editedIn(next);
    },
    save,
    chosen,
    FORM_NAME,
  );
  const { saved, saving, clearProblem, showProblem } = state;
  // A list that is closing still takes a press, with what it knew when it was
  // open. So a change is refused here too, by what is true now.
  const isSaving = useRef(saving);
  isSaving.current = saving;
  const mailbox = watched?.mailboxes.find((one) => one.mailboxKey === chosen);
  const guard = useLeaveGuard(
    state,
    [
      chosen === undefined
        ? "Household mailboxes"
        : (mailbox?.emailAddress ?? "New mailbox"),
    ],
    askToLeave,
  );

  // From a mailbox the frame leads back to the page before one is chosen.
  const inside = chosen !== undefined;
  useEffect(() => {
    if (!innerBack || !inside) return;
    innerBack.current = () => guard.request(() => setChosen(undefined));
    return () => {
      innerBack.current = null;
    };
  });

  const remove = (mailboxKey: string) => {
    setRemovingKey(mailboxKey);
    clearProblem();
    features
      .removeMailbox(mailboxKey)
      .then((next) => {
        setWatched(next);
        setChosen((now) => (now === mailboxKey ? undefined : now));
      }, showProblem)
      .finally(() => setRemovingKey(undefined));
  };

  const choose = (key: string) => {
    if (key !== chosen) guard.request(() => setChosen(key));
  };
  const column = watched ? (
    <MailboxColumn
      className={phone ? "w-full!" : undefined}
      watched={watched}
      chosenKey={chosen}
      onChoose={choose}
      onAdd={() => choose(ADDING)}
    />
  ) : null;

  const empty = watched?.mailboxes.length === 0;
  // One mailbox: its owner by name alone reads better in the sentence.
  const owner =
    watched?.people.find((one) => one.personId === mailbox?.ownerPersonId)
      ?.personName ?? "Removed person";
  const head =
    chosen === ADDING
      ? {
          path: ["Email", "New mailbox"],
          title: "New mailbox",
          sentence:
            "Use an app password from the mail provider, not your own password.",
        }
      : mailbox
        ? {
            path: ["Email", mailbox.emailAddress],
            title: mailbox.emailAddress,
            sentence:
              mailbox.ownerPersonId === null
                ? "A household mailbox."
                : `${owner}’s mailbox.`,
          }
        : {
            path: ["Email"],
            title: "Email",
            sentence: `The mailboxes Heem watches for new emails.${empty ? "" : " Choose one to change it."}`,
          };

  return (
    <div className="relative flex min-w-0 flex-1 gap-4">
      {phone ? null : column}
      <FeaturePage
        {...head}
        state={state}
        onUnsavedChanges={onUnsavedChanges}
        hasOwnSave={state.draft !== undefined && isShortGmail(state.draft)}
      >
        {(draft, onChange) =>
          "householdKeptForDays" in draft ? (
            <>
              {phone ? column : null}
              {watched ? (
                <BackgroundModelStatus
                  model={watched.backgroundModel}
                  onOpen={() => guard.request(() => onOpenAiProviders?.())}
                />
              ) : null}
              {empty ? (
                <Surface>
                  <EmptyLine>No mailbox yet. Heem reads no email.</EmptyLine>
                </Surface>
              ) : null}
              {watched?.mailboxes.some((one) => one.ownerPersonId === null) ? (
                <fieldset disabled={saving} className="contents">
                  <HouseholdKeptGroup
                    draft={draft}
                    saved={saved as HouseholdKept}
                    onChange={onChange}
                    mailboxes={watched.mailboxes}
                  />
                </fieldset>
              ) : null}
            </>
          ) : (
            // Nothing is edited while a save or the removal is on its way.
            <fieldset
              disabled={saving || removingKey !== undefined}
              className="contents"
            >
              <MailboxView
                draft={draft}
                passwordLost={state.secretLost}
                isConnecting={saving}
                onConnect={() => void state.save()}
                isConnected={
                  connectedKey !== undefined &&
                  draft.mailboxKey === connectedKey
                }
                saved={
                  draft.mailboxKey === undefined
                    ? undefined
                    : (saved as MailboxDraft)
                }
                onChange={(next) => {
                  if (!isSaving.current) onChange(next);
                }}
                people={watched?.people ?? []}
                backgroundModel={watched?.backgroundModel ?? null}
                removing={removingKey === draft.mailboxKey}
                onRemove={() => {
                  if (draft.mailboxKey !== undefined) remove(draft.mailboxKey);
                }}
              />
            </fieldset>
          )
        }
      </FeaturePage>
      {guard.sheet}
    </div>
  );
}

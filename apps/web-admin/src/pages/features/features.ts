// The features interface is not in the protocol yet. This is its shape and an
// in-memory fake that stands in for the server: one load and one save for each
// page. A save resolves after the fake "server" stored it; that is the
// acknowledgement the save bar waits for.
//
// Every list record carries a field that ends in "Key". `countChanges` matches
// records by it.

import type {
  ClipboardHistoryLimit,
  EmailNotificationLevel,
  EmailSignInOutcome,
  ServiceUsage,
  SmtpSecurity,
  Weekday,
} from "@heem/bridge";
import wayOfTalkingFile from "../../../../server/src/harness/way_of_talking.txt?raw";
import { type WeekWindow, windowsFromServer } from "./weekSchedule";

// Routing, per person.

/** How a notification arrives. */
export type RoutingHow = "silently" | "sound" | "spoken";

/**
 * Where a rule sends: a device of the person, of the household or of someone
 * else, or another person. `removed`: a device or person that is gone.
 */
export type RoutingTarget = {
  targetKind:
    | "own-device"
    | "household-device"
    | "other-device"
    | "person"
    | "removed";
  /** The id of the device or the person: names are not unique. */
  targetId: string;
  targetName: string;
};

/** What a rule is for: every notification, or those of a source such as "email". */
export type RuleWhat = "everything" | { sourceName: string };

/** One rule: what, when, where, how. */
export type RoutingRule = {
  /** The id the server stores it under. A new rule gets its own when it is made. */
  ruleKey: string;
  what: RuleWhat;
  /** When it holds. None: always. */
  windows: WeekWindow[];
  where: RoutingTarget[];
  how: RoutingHow;
};

export type PersonRouting = {
  personName: string;
  /** The phone a notification that matches no rule goes to. Empty: no phone. */
  fallbackDeviceName: string;
  fallbackDeviceId: string;
  quietWindows: WeekWindow[];
  rules: RoutingRule[];
  /** What a rule can send to. */
  targetChoices: RoutingTarget[];
};

/** A person whose routing an admin can open. */
export type RoutingPerson = {
  personId: string;
  personEmail: string;
  personName: string;
};

// Feedback.

export type FeedbackKind = "bug" | "idea";

export type FeedbackReport = {
  reportKey: string;
  kind: FeedbackKind;
  senderName: string;
  title: string;
  /** "2026-12-01". */
  sentOn: string;
  /** What the issue says: the person's own words, or an admin's edit of them. */
  words: string;
  /** Facts attached to the report that the admin may remove, the app version, platform and device among them. */
  attachedFacts: { factKey: string; label: string; value: string }[];
  logLines: { lineKey: string; text: string }[];
  /** The pictures the person added, that are still in the issue. In pixels. */
  pictures: { pictureKey: string; width: number; height: number }[];
  /** The server's revision of the report as it was read for this page. */
  shownRevision?: number;
  /** The repository the issue goes to, as `owner/name`. */
  repository: string;
  /**
   * `uncertain`: a send ended without saying whether the issue was made.
   * `sent`: sent or marked as reported from this page, which shows it until
   * the page is opened again. One whose pictures are not in the issue stays.
   */
  sendState: "waiting" | "sending" | "uncertain" | "sent";
  /** The issue of a report that is sent. Left out: filed by hand. */
  issueLink?: string;
  /** Why the pictures are not in that issue. */
  picturesProblem?: string;
};

/** The reports that wait now, for a page that shows some of them already. */
export type WaitingReports = {
  /** All of them, the newest first. */
  reportKeys: string[];
  /** Those the page does not show yet. */
  newReports: FeedbackReport[];
};

export type FeedbackReports = {
  reports: FeedbackReport[];
};

/** What the server knows of the admin's own GitHub token. Never the token. */
export type GithubToken = {
  check:
    | "not_set"
    | "works"
    | "rights_unknown"
    | "lacks_right"
    | "not_accepted"
    | "not_checked";
  /** The GitHub account it belongs to, when GitHub said so. */
  login?: string;
  /** The repository reports go to, as `owner/name`. */
  repository: string;
};

/** The issue of a sent report, and why its pictures are not in it. */
export type SentIssue = { issueLink?: string; picturesProblem?: string };

/** The end of a send: it was sent, or the report as it is now and why not. */
export type FeedbackSent =
  | ({ sent: true } & SentIssue)
  | { sent: false; report: FeedbackReport; problem: string };

/** GitHub's page for a new issue, or the report as it is now and why not. */
export type FilledInIssue =
  | { link: string }
  | { report: FeedbackReport; problem: string };

// Wallpapers.

export type WallpaperPicture = {
  pictureKey: string;
  /** An address to show it from. Without one, its file is read by its key. */
  src?: string;
  /** A picture added here and not sent yet. */
  file?: File;
};

export type WallpaperGallery = {
  galleryKey: string;
  name: string;
  pictures: WallpaperPicture[];
  /** The devices that show this gallery, in the order of `householdDevices`. */
  deviceKeys: string[];
  /** Every household device without a gallery of its own shows this one. */
  allHouseholdDevices: boolean;
  /** From 1 minute to 1 day (1440). */
  changeEveryMinutes: number;
  /** Members may add pictures to it. */
  membersMayAdd: boolean;
};

export type WallpaperGalleries = {
  galleries: WallpaperGallery[];
  /** Every household device, to choose from. */
  householdDevices: { deviceKey: string; deviceName: string }[];
};

/**
 * How far a new picture is: the percent of its file that is sent, then
 * "stored" once the server has it, or "failed" when it did not get in.
 */
export type UploadProgress = number | "stored" | "failed";

/** The largest picture file the server takes (`crates/protocol/src/wallpapers.rs`). */
export const PICTURE_MAX_BYTES = 20 * 1024 * 1024;

const PICTURE_TYPES = ["image/jpeg", "image/png", "image/webp"];

/** Why the server would not take this file, or nothing when it would. */
export function pictureRefusal(file: File): string | undefined {
  if (!PICTURE_TYPES.includes(file.type)) {
    return "only JPEG, PNG and WebP photos can be added";
  }
  if (file.size === 0) return "the file is empty";
  if (file.size > PICTURE_MAX_BYTES) return "it is over 20 MB";
  return undefined;
}

let newKeys = 0;

/** A key for what a page made and the server has not stored yet. */
export function newKey(): string {
  newKeys += 1;
  return `new-${newKeys}`;
}

export function isNewKey(key: string): boolean {
  return key.startsWith("new-");
}

// Backups, the copies made before updates.

export type BackupCopy = {
  copyKey: string;
  /** The day and time, "2026-11-14 09:30". */
  madeOn: string;
  /** The version that made the copy: the one that ran before the update. */
  version: string;
  sizeBytes: number;
};

export type BackupCopies = {
  copies: BackupCopy[];
  /** Copies older than this are removed on their own. `null` is off. */
  autoRemoveAfterDays: number | null;
};

// Timers, alarms and reminders, in names and counts. Read-only.

export type HouseholdTimer = {
  timerKey: string;
  kind: "timer" | "alarm" | "reminder";
  /** May be empty. */
  label: string;
  /** Who set it. Empty: nobody was recognised. */
  personName: string;
  /** False for an alarm that is off. */
  switchedOn: boolean;
};

export type HouseholdTimers = {
  /** Every timer and alarm, and the reminders of nobody in particular. */
  timers: HouseholdTimer[];
  /** Every person, with how many reminders they have. */
  people: { personKey: string; personName: string; reminderCount: number }[];
};

// Lists, in names and counts. Read-only.

export type HouseholdLists = {
  /** The lists the household shares. */
  lists: { listKey: string; name: string; entryCount: number }[];
  /** Every person, with how much is on their own lists. */
  people: {
    personKey: string;
    personName: string;
    listCount: number;
    entryCount: number;
  }[];
};

// Email.

/** A mailbox the server watches. Its app password is never given back. */
export type Mailbox = {
  /** The server's key. None: a mailbox that is not stored yet. */
  mailboxKey?: string;
  /** The person it belongs to. Null: the household. */
  ownerPersonId: string | null;
  emailAddress: string;
  loginName: string;
  imapHost: string;
  imapPort: number;
  smtpHost: string;
  smtpPort: number;
  smtpSecurity: SmtpSecurity;
  notificationLevel: EmailNotificationLevel;
  keptForDays: number;
  hasAppPassword: boolean;
};

/** A mailbox as it is edited. */
export type MailboxDraft = Mailbox & {
  /** What was typed for the app password. Empty: the stored one stays. */
  newAppPassword: string;
};

export type WatchedMailboxes = {
  mailboxes: Mailbox[];
  /** Who a mailbox belongs to or can belong to. */
  people: {
    personId: string;
    personName: string;
    email: string;
    /** The name that is set, which a notification calls them by. None: not set. */
    notificationName?: string;
    /** Removed from the household: no mailbox is moved to them. */
    removed?: boolean;
  }[];
  /** Without a model for background work no summary is made. */
  backgroundModel: MailboxesModel | null;
};

/** The household's model for background work, as the Email page says it. */
export type MailboxesModel = {
  providerTitle: string;
  modelName: string;
  /** False when the provider is no longer set up: nothing is sent to it. */
  providerAskable: boolean;
};

const TEXT_FIELDS = [
  "emailAddress",
  "loginName",
  "imapHost",
  "smtpHost",
] as const;

/** The draft as it is sent: without the spaces around what was typed. */
export function trimmed(draft: MailboxDraft, saved?: Mailbox): MailboxDraft {
  const next = { ...draft };
  for (const field of TEXT_FIELDS) {
    // What was not edited stays exactly as stored, or it would be a change.
    if (draft[field] !== saved?.[field]) next[field] = draft[field].trim();
  }
  return next;
}

/**
 * Whether the server takes the edited mailbox for another one: it deletes the
 * kept emails and needs the app password again
 * (`apps/server/src/email/admin.rs`).
 */
export function isAnotherMailbox(saved: Mailbox, edited: Mailbox): boolean {
  return (
    saved.ownerPersonId !== edited.ownerPersonId ||
    saved.emailAddress !== edited.emailAddress ||
    saved.imapHost !== edited.imapHost ||
    saved.loginName !== edited.loginName
  );
}

// Clipboard.

export type ClipboardHistory = {
  /** How long everyone's history is kept. */
  historyLimit: ClipboardHistoryLimit;
  /** What is kept now, for every person. Read-only. */
  keptItemCount: number;
  keptTextBytes: number;
};

// Conversations.

/** The choices of `conversation_mode`, as every page shows them. */
export const CONVERSATION_MODES = [
  { value: "assistant_decides", label: "The assistant decides" },
  { value: "continuous", label: "Continuous" },
];

export type ConversationMode = "assistant_decides" | "continuous";

/** The household's choice for conversations that are not calls. */
export type ConversationSettings = {
  /** How one goes on after an answer. */
  mode: ConversationMode;
  /** The long silence that ends one, as it is typed. */
  silenceSeconds: string;
  /** How long a card that was asked for stays large, as it is typed. */
  cardSeconds: string;
};

/** What holds while the household has chosen nothing. */
export const DEFAULT_CONVERSATIONS: ConversationSettings = {
  mode: "assistant_decides",
  silenceSeconds: "30",
  cardSeconds: "10",
};

// The household.

/** How an assistant talks when nobody chose other words: the server's own file. */
export const BUILT_IN_WAY_OF_TALKING = wayOfTalkingFile.trim();

export type HomeSettings = {
  /** An IANA name such as `Europe/Amsterdam`. Empty when none is set. */
  timeZone: string;
  /** The zone was taken from a device, and no admin has saved it yet. */
  zoneFromDevice: boolean;
  /** How every assistant without its own words talks. */
  wayOfTalking: string;
  /** No hourly digest email from this minute of the day. */
  digestNightStartsMinute: number;
  /** Until this one. */
  digestNightEndsMinute: number;
};

/** The night while an admin has not chosen one: 22:00 to 07:00, as on the server. */
export const DEFAULT_DIGEST_NIGHT = {
  digestNightStartsMinute: 22 * 60,
  digestNightEndsMinute: 7 * 60,
};

// Live information.

/** A town of the server's list. */
export type Town = {
  townId: number;
  townName: string;
  /** The region and the country in letters, such as "IL, US". */
  place: string;
};

/** Where the web search and the weather come from. */
export type LiveInformation = {
  /** The address of the household's SearXNG. Empty: no web search. */
  searchAddress: string;
  /** The most searches a day, as it is typed. Empty: no limit. */
  searchesPerDay: string;
  /** How many were made today. Read-only. */
  searchesToday: number;
  weatherService: "none" | "openweather" | "met_norway";
  /** Whether a key is stored. The key is never given back. */
  hasOpenweatherKey: boolean;
  /** What was typed for the key. Empty: the stored one stays. */
  newOpenweatherKey: string;
  /** What MET Norway gets with every request. */
  metNorwayContact: string;
  town: Town | null;
};

export type LiveInformationKind = "web_search" | "weather";

export type UsageService = ServiceUsage["service_name"];

/** When the admins are warned about a limit. */
export type UsageSettings = {
  /** In percent, as it is typed. Empty: only when a limit is reached. */
  warnAtPercent: string;
  /** What is left at Cartesia, in credits, as it is typed. Empty: no warning. */
  warnBelowCartesia: string;
  /** What is left at Deepgram, in dollars, as it is typed. Empty: no warning. */
  warnBelowDeepgram: string;
  /** Whether a key is stored. The key is never given back. */
  hasCartesiaAdminKey: boolean;
  /** What was typed for the key. Empty: the stored one stays. */
  newCartesiaAdminKey: string;
};

/** What the services told, and the settings. */
export type UsageNow = {
  services: ServiceUsage[];
  /** The server is asking them now: look again in a moment. */
  isAsking: boolean;
  settings: UsageSettings;
};

/** The household's own app at Google, with which people sign in to Heem. */
export type GoogleApp = {
  /** Empty: nobody signs in with Google. */
  clientId: string;
  /** Whether a secret is stored. It is never given back. */
  hasClientSecret: boolean;
  /** What was typed for the secret. Empty: the stored one stays. */
  newClientSecret: string;
};

export interface FeaturesInterface {
  loadGoogleApp(): Promise<GoogleApp>;
  saveGoogleApp(draft: GoogleApp): Promise<GoogleApp>;
  /** Asks Google about the stored app. */
  testGoogleApp(): Promise<{ works: boolean; line: string }>;
  listRoutingPeople(): Promise<RoutingPerson[]>;
  loadRouting(personEmail: string): Promise<PersonRouting>;
  saveRouting(
    personEmail: string,
    draft: PersonRouting,
    /** What the draft was made from: only the difference is a change. */
    base: PersonRouting,
  ): Promise<PersonRouting>;
  loadFeedback(): Promise<FeedbackReports>;
  saveFeedback(feedback: FeedbackReports): Promise<FeedbackReports>;
  /** Calls `onChange` when a report came in, was sent or was marked. Gives the way to stop. */
  watchFeedback(onChange: () => void): () => void;
  readWaitingReports(shownKeys: string[]): Promise<WaitingReports>;
  /** The address of a picture, exactly as it goes into the issue. */
  readReportPicture(reportKey: string, pictureKey: string): Promise<string>;
  /** Creates the issue at once, with the admin's own token. */
  sendFeedback(report: FeedbackReport): Promise<FeedbackSent>;
  /** Try again to put the pictures of a sent report into its issue. */
  addFeedbackPictures(reportKey: string): Promise<SentIssue>;
  /**
   * The address of GitHub's page for a new issue with this report filled in, cut
   * to fit. It holds the report's words, so it is read for one press and never
   * kept, and there is none when the report is not what the page shows.
   */
  readFilledInIssue(report: FeedbackReport): Promise<FilledInIssue>;
  /** The admin filed it on GitHub by hand: it leaves the list at once. */
  markFeedbackReported(reportKey: string): Promise<void>;
  /** The issue stays without the pictures that could not be put into it. */
  leaveFeedbackPicturesOut(reportKey: string): Promise<void>;
  /** The state of the admin's own token. The server asks GitHub. */
  readGithubToken(): Promise<GithubToken>;
  /** Rejects when GitHub does not take the token: nothing is stored then. */
  saveGithubToken(token: string): Promise<GithubToken>;
  removeGithubToken(): Promise<GithubToken>;
  loadWallpapers(): Promise<WallpaperGalleries>;
  saveWallpapers(
    wallpapers: WallpaperGalleries,
    /**
     * The saved value of the page that saves. Only what differs from it is
     * changed: never what another page or session read or stored since.
     */
    base: WallpaperGalleries,
    /** Told how far each new picture is, by its key in `wallpapers`. */
    onUpload?: (pictureKey: string, progress: UploadProgress) => void,
  ): Promise<WallpaperGalleries>;
  /** Acts at once, not with the save bar. */
  removeWallpaperGallery(galleryKey: string): Promise<void>;
  /** The file of a stored picture, to show it. Undefined when there is none. */
  readWallpaperPicture(pictureKey: string): Promise<Blob | undefined>;
  loadBackups(): Promise<BackupCopies>;
  saveBackups(backups: BackupCopies): Promise<BackupCopies>;
  /** Acts at once, not with the save bar. Gives back what the server holds. */
  removeBackupCopy(copyKey: string): Promise<BackupCopies>;
  loadTimers(): Promise<HouseholdTimers>;
  loadLists(): Promise<HouseholdLists>;
  loadMailboxes(): Promise<WatchedMailboxes>;
  /** Whether both mail servers take the login name and the typed app password. */
  tryMailSignIn(draft: MailboxDraft): Promise<EmailSignInOutcome>;
  /** Adds a mailbox (no `saved`), or changes the one the page showed as `saved`. */
  saveMailbox(
    draft: MailboxDraft,
    saved?: Mailbox,
  ): Promise<{ watched: WatchedMailboxes; mailboxKey?: string }>;
  /** Sets the kept time on every household mailbox, one by one. */
  saveHouseholdKeptDays(keptForDays: number): Promise<WatchedMailboxes>;
  /** Acts at once, not with the save bar. Gives back what the server holds. */
  removeMailbox(mailboxKey: string): Promise<WatchedMailboxes>;
  loadClipboard(): Promise<ClipboardHistory>;
  /** Stores the limit. Gives back the counts after it. */
  saveClipboard(clipboard: ClipboardHistory): Promise<ClipboardHistory>;
  loadConversations(): Promise<ConversationSettings>;
  /** `saved` is what the page was made from: only what differs is stored. */
  saveConversations(
    conversations: ConversationSettings,
    saved: ConversationSettings,
  ): Promise<ConversationSettings>;
  loadHome(): Promise<HomeSettings>;
  /** `saved` is what the page was made from: only what differs is stored. */
  saveHome(home: HomeSettings, saved: HomeSettings): Promise<HomeSettings>;
  loadLiveInformation(): Promise<LiveInformation>;
  /** `saved` is what the page was made from: only what differs is changed. */
  saveLiveInformation(
    draft: LiveInformation,
    saved: LiveInformation,
  ): Promise<LiveInformation>;
  /** Tries what is stored. The line says what came back or what failed. */
  testLiveInformation(
    kind: LiveInformationKind,
  ): Promise<{ works: boolean; line: string }>;
  /** The towns with a name that starts like this, the largest first. */
  findTowns(nameStart: string): Promise<Town[]>;
  loadUsage(): Promise<UsageNow>;
  /** `saved` is what the page was made from: only what differs is changed. */
  saveUsage(draft: UsageSettings, saved: UsageSettings): Promise<UsageNow>;
}

/** A small gradient picture as a data address, so no binary file is needed. */
export function gradientPicture(from: string, to: string): string {
  const svg =
    '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300">' +
    '<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">' +
    `<stop offset="0" stop-color="${from}"/><stop offset="1" stop-color="${to}"/>` +
    '</linearGradient></defs><rect width="400" height="300" fill="url(#g)"/></svg>';
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

const SEED_PEOPLE: RoutingPerson[] = [
  { personId: "ian", personEmail: "ian@home.example", personName: "Ian" },
  { personId: "sanne", personEmail: "sanne@home.example", personName: "Sanne" },
  { personId: "daan", personEmail: "daan@home.example", personName: "Daan" },
];

const seedTarget = (
  targetKind: RoutingTarget["targetKind"],
  targetName: string,
): RoutingTarget => ({ targetKind, targetId: targetName, targetName });
const seedShared = [
  seedTarget("household-device", "Home-office desktop"),
  seedTarget("household-device", "Kitchen tablet"),
];
const WORK_DAYS: Weekday[] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
];

const SEED_ROUTING: Record<string, PersonRouting> = {
  "ian@home.example": {
    personName: "Ian",
    fallbackDeviceName: "Ian's phone",
    fallbackDeviceId: "Ian's phone",
    quietWindows: windowsFromServer([
      { weekdays: WORK_DAYS, start_minute: 1350, end_minute: 420 },
      { weekdays: ["saturday"], start_minute: 1380, end_minute: 540 },
      { weekdays: ["wednesday"], start_minute: 780, end_minute: 870 },
      { weekdays: ["sunday"], start_minute: 0, end_minute: 0 },
    ]),
    rules: [
      {
        ruleKey: "rule-1",
        what: { sourceName: "email" },
        windows: windowsFromServer([
          { weekdays: WORK_DAYS, start_minute: 540, end_minute: 1020 },
        ]),
        where: [seedTarget("household-device", "Home-office desktop")],
        how: "sound",
      },
      {
        ruleKey: "rule-2",
        what: "everything",
        windows: [],
        where: [seedTarget("own-device", "Ian's phone")],
        how: "silently",
      },
      {
        ruleKey: "rule-3",
        what: { sourceName: "Signal" },
        windows: [],
        where: [
          seedTarget("household-device", "Kitchen tablet"),
          seedTarget("person", "Sanne"),
        ],
        how: "spoken",
      },
      {
        ruleKey: "rule-4",
        what: { sourceName: "Slack" },
        windows: [],
        where: [
          {
            targetKind: "removed",
            targetId: "device:old",
            targetName: "Removed device",
          },
        ],
        how: "sound",
      },
    ],
    targetChoices: [
      seedTarget("own-device", "Ian's phone"),
      seedTarget("own-device", "Ian's laptop"),
      ...seedShared,
      seedTarget("person", "Sanne"),
      seedTarget("person", "Daan"),
    ],
  },
  "sanne@home.example": {
    personName: "Sanne",
    fallbackDeviceName: "Sanne's phone",
    fallbackDeviceId: "Sanne's phone",
    quietWindows: windowsFromServer([
      { weekdays: WORK_DAYS, start_minute: 1380, end_minute: 390 },
    ]),
    rules: [
      {
        ruleKey: "rule-1",
        what: "everything",
        windows: [],
        where: [seedTarget("own-device", "Sanne's phone")],
        how: "sound",
      },
    ],
    targetChoices: [
      seedTarget("own-device", "Sanne's phone"),
      ...seedShared,
      seedTarget("person", "Ian"),
      seedTarget("person", "Daan"),
    ],
  },
  "daan@home.example": {
    personName: "Daan",
    fallbackDeviceName: "",
    fallbackDeviceId: "",
    quietWindows: [],
    rules: [],
    targetChoices: [
      seedTarget("own-device", "Daan's tablet"),
      ...seedShared,
      seedTarget("person", "Ian"),
      seedTarget("person", "Sanne"),
    ],
  },
};

const FEEDBACK_REPOSITORY = "ianwijma/virtual-assistant-feedback";

/** Where a report of the mock goes, and that nobody sent it yet. */
const SEED_WAITING = {
  repository: FEEDBACK_REPOSITORY,
  sendState: "waiting",
} as const;

/** The pictures of the mock's first report, by key: a screen and a phone. */
const MOCK_PICTURES: Record<string, string> = {
  "picture-0": `<svg xmlns="http://www.w3.org/2000/svg" width="480" height="300"><rect width="480" height="300" fill="#20415a"/><rect x="40" y="40" width="400" height="60" rx="8" fill="#4a7c9b"/><rect x="40" y="130" width="250" height="120" rx="8" fill="#315d78"/></svg>`,
  "picture-1": `<svg xmlns="http://www.w3.org/2000/svg" width="240" height="400"><rect width="240" height="400" fill="#2c4a3b"/><circle cx="120" cy="150" r="70" fill="#5f9a7c"/><rect x="50" y="280" width="140" height="50" rx="25" fill="#87c0a3"/></svg>`,
};

const SEED_FEEDBACK: FeedbackReports = {
  reports: [
    {
      ...SEED_WAITING,
      reportKey: "report-1",
      kind: "bug",
      senderName: "Sanne",
      title: "The kitchen tablet does not wake when I speak",
      sentOn: "2026-12-01",
      words:
        "I say the wake word from the counter and nothing happens. It works from the sofa.",
      attachedFacts: [
        { factKey: "fact-1", label: "App version", value: "0.8.2" },
        { factKey: "fact-2", label: "Platform", value: "Android 15" },
        { factKey: "fact-3", label: "Device", value: "Kitchen tablet" },
        { factKey: "fact-4", label: "Microphone", value: "Built-in, 1 of 1" },
        { factKey: "fact-5", label: "Battery", value: "Charging, 82%" },
      ],
      logLines: [
        { lineKey: "line-1", text: "12:01:04 listen: wake word score 0.31" },
        { lineKey: "line-2", text: "12:01:09 listen: wake word score 0.28" },
        { lineKey: "line-3", text: "12:01:15 listen: no wake word" },
      ],
      pictures: [
        { pictureKey: "picture-0", width: 480, height: 300 },
        { pictureKey: "picture-1", width: 240, height: 400 },
      ],
    },
    {
      ...SEED_WAITING,
      reportKey: "report-2",
      kind: "idea",
      senderName: "Daan",
      title: "Let me pick a darker wallpaper at night",
      sentOn: "2026-11-27",
      words: "The wallpaper is too bright in my room in the evening.",
      attachedFacts: [
        { factKey: "fact-1", label: "App version", value: "0.8.1" },
        { factKey: "fact-2", label: "Platform", value: "Android 14" },
        { factKey: "fact-3", label: "Device", value: "Daan's tablet" },
        { factKey: "fact-4", label: "Screen", value: "10 inch" },
      ],
      logLines: [],
      pictures: [],
    },
  ],
};

const SEED_WALLPAPERS: WallpaperGalleries = {
  householdDevices: [
    { deviceKey: "device-1", deviceName: "Kitchen tablet" },
    { deviceKey: "device-2", deviceName: "Hall tablet" },
    { deviceKey: "device-3", deviceName: "Living-room display" },
  ],
  galleries: [
    {
      galleryKey: "gallery-1",
      name: "Family trips",
      pictures: [
        {
          pictureKey: "picture-1",
          src: gradientPicture("#f6a35c", "#5b3a8c"),
        },
        {
          pictureKey: "picture-2",
          src: gradientPicture("#6fb7d6", "#1e4d5c"),
        },
        {
          pictureKey: "picture-3",
          src: gradientPicture("#8bc48a", "#1f4a2e"),
        },
      ],
      deviceKeys: ["device-1", "device-3"],
      allHouseholdDevices: false,
      changeEveryMinutes: 5,
      membersMayAdd: false,
    },
    {
      galleryKey: "gallery-2",
      name: "Calm colours",
      pictures: [
        {
          pictureKey: "picture-4",
          src: gradientPicture("#a8c8f0", "#e8f0fb"),
        },
        {
          pictureKey: "picture-5",
          src: gradientPicture("#b7dcc0", "#eef8f0"),
        },
      ],
      deviceKeys: ["device-2"],
      allHouseholdDevices: false,
      changeEveryMinutes: 60,
      membersMayAdd: true,
    },
  ],
};

const SEED_BACKUPS: BackupCopies = {
  autoRemoveAfterDays: 90,
  copies: [
    {
      copyKey: "copy-1",
      madeOn: "2026-11-14 09:30",
      version: "0.8.2",
      sizeBytes: 412_000_000,
    },
    {
      copyKey: "copy-2",
      madeOn: "2026-10-02 21:05",
      version: "0.8.1",
      sizeBytes: 398_000_000,
    },
    {
      copyKey: "copy-3",
      madeOn: "2026-08-19 07:45",
      version: "0.8.0",
      sizeBytes: 371_000_000,
    },
  ],
};

const SEED_TIMERS: HouseholdTimers = {
  timers: [
    {
      timerKey: "timer-1",
      kind: "alarm",
      label: "School run",
      personName: "Sanne",
      switchedOn: true,
    },
    {
      timerKey: "timer-2",
      kind: "timer",
      label: "Pasta",
      personName: "",
      switchedOn: true,
    },
    {
      timerKey: "timer-3",
      kind: "alarm",
      label: "Weekend lie-in",
      personName: "Daan",
      switchedOn: false,
    },
    {
      timerKey: "timer-4",
      kind: "reminder",
      label: "Put the bins out",
      personName: "",
      switchedOn: true,
    },
  ],
  people: [
    { personKey: "person-1", personName: "Ian", reminderCount: 6 },
    { personKey: "person-2", personName: "Sanne", reminderCount: 1 },
    { personKey: "person-3", personName: "Daan", reminderCount: 0 },
  ],
};

const SEED_LISTS: HouseholdLists = {
  lists: [
    { listKey: "list-1", name: "Groceries", entryCount: 3 },
    { listKey: "list-2", name: "Holiday packing", entryCount: 2 },
  ],
  people: [
    {
      personKey: "person-1",
      personName: "Ian",
      listCount: 3,
      entryCount: 14,
    },
    {
      personKey: "person-2",
      personName: "Sanne",
      listCount: 1,
      entryCount: 1,
    },
    {
      personKey: "person-3",
      personName: "Daan",
      listCount: 0,
      entryCount: 0,
    },
  ],
};

const seedMailbox = (
  mailboxKey: string,
  ownerPersonId: string | null,
  emailAddress: string,
  keptForDays: number,
): Mailbox => ({
  mailboxKey,
  ownerPersonId,
  emailAddress,
  loginName: emailAddress,
  imapHost: "imap.home.example",
  imapPort: 993,
  smtpHost: "smtp.home.example",
  smtpPort: 465,
  smtpSecurity: "tls",
  notificationLevel: "least",
  keptForDays,
  hasAppPassword: true,
});

const SEED_MAILBOXES: WatchedMailboxes = {
  mailboxes: [
    seedMailbox("mailbox-1", null, "family@home.example", 7),
    seedMailbox("mailbox-2", null, "bills@home.example", 90),
    seedMailbox("mailbox-3", "person-1", "alex@home.example", 7),
  ],
  people: [
    {
      personId: "person-1",
      personName: "Alex",
      email: "alex@home.example",
      notificationName: "Alex",
    },
    {
      personId: "person-2",
      personName: "Sam",
      email: "sam@home.example",
      notificationName: "Sam",
    },
  ],
  backgroundModel: null,
};

const SEED_CLIPBOARD: ClipboardHistory = {
  historyLimit: "forever",
  keptItemCount: 4213,
  keptTextBytes: 18_200_000,
};

const SEED_TOWNS: Town[] = [
  { townId: 1, townName: "Utrecht", place: "NL" },
  { townId: 2, townName: "Utrera", place: "ES" },
  { townId: 3, townName: "Springfield", place: "MO, US" },
];

const SEED_LIVE_INFORMATION: LiveInformation = {
  searchAddress: "https://search.home.example",
  searchesPerDay: "",
  searchesToday: 12,
  weatherService: "openweather",
  hasOpenweatherKey: true,
  newOpenweatherKey: "",
  metNorwayContact: "",
  town: { townId: 1, townName: "Utrecht", place: "NL" },
};

/** Usage limits around now, so that the times on the page are believable. */
function seedUsage(): UsageNow {
  const now = Date.now();
  const hour = 60 * 60 * 1000;
  const percent = (used_percent: number) =>
    ({ type: "percent", used_percent }) as const;
  return {
    services: [
      {
        service_name: "claude_code",
        limits: [
          {
            limit_key: "five_hour",
            limit_name: "5 hours",
            amount: percent(86),
            starts_again_at: now + 2 * hour,
          },
          {
            limit_key: "seven_day",
            limit_name: "Week",
            amount: percent(41),
            starts_again_at: now + 70 * hour,
          },
        ],
        told_at: now,
        problem: null,
      },
      {
        service_name: "codex",
        limits: [
          {
            limit_key: "codex:primary",
            limit_name: "Week",
            amount: percent(12),
            starts_again_at: now + 110 * hour,
          },
        ],
        told_at: now,
        problem: null,
      },
      {
        service_name: "elevenlabs",
        limits: [
          {
            limit_key: "characters",
            limit_name: "Characters",
            amount: {
              type: "out_of",
              used_amount: 62_300,
              limit_amount: 100_000,
              unit: "characters",
            },
            starts_again_at: now + 400 * hour,
          },
        ],
        told_at: now,
        problem: null,
      },
      {
        service_name: "cartesia",
        limits: [],
        told_at: null,
        problem: "Cartesia tells what is left only with an admin key.",
      },
      {
        service_name: "deepgram",
        limits: [
          {
            limit_key: "balance:home",
            limit_name: "Money left",
            amount: { type: "left", left_amount: 41.2, unit: "dollars" },
            starts_again_at: null,
          },
        ],
        told_at: now,
        problem: null,
      },
    ],
    isAsking: false,
    settings: {
      warnAtPercent: "80",
      warnBelowCartesia: "",
      warnBelowDeepgram: "10",
      hasCartesiaAdminKey: false,
      newCartesiaAdminKey: "",
    },
  };
}

/** One stored value: load gives a copy, save stores a copy and gives it back. */
function makeStore<T>(seed: T) {
  let stored = structuredClone(seed);
  return {
    async load(): Promise<T> {
      return structuredClone(stored);
    },
    async save(next: T): Promise<T> {
      stored = structuredClone(next);
      return structuredClone(stored);
    },
    /** A change that acts at once, on what is stored. */
    async change(apply: (current: T) => T): Promise<T> {
      stored = apply(structuredClone(stored));
      return structuredClone(stored);
    },
  };
}

/** An in-memory features interface with a believable household in it. */
export function createFakeFeaturesInterface(): FeaturesInterface {
  const routingByEmail = new Map(
    Object.entries(SEED_ROUTING).map(
      ([personEmail, routing]) =>
        [personEmail, structuredClone(routing)] as const,
    ),
  );
  const feedback = makeStore(SEED_FEEDBACK);
  const takeOffList = async (reportKey: string) => {
    await feedback.change((current) => ({
      reports: current.reports.filter((one) => one.reportKey !== reportKey),
    }));
  };
  const githubToken = makeStore<GithubToken>({
    check: "not_set",
    repository: FEEDBACK_REPOSITORY,
  });
  const wallpapers = makeStore(SEED_WALLPAPERS);
  const backups = makeStore(SEED_BACKUPS);
  const timers = makeStore(SEED_TIMERS);
  const lists = makeStore(SEED_LISTS);
  const mailboxes = makeStore(SEED_MAILBOXES);
  const clipboard = makeStore(SEED_CLIPBOARD);
  const conversations = makeStore(DEFAULT_CONVERSATIONS);
  const home = makeStore<HomeSettings>({
    timeZone: "Europe/Amsterdam",
    zoneFromDevice: true,
    wayOfTalking: BUILT_IN_WAY_OF_TALKING,
    ...DEFAULT_DIGEST_NIGHT,
  });
  const liveInformation = makeStore(SEED_LIVE_INFORMATION);
  const usage = makeStore(seedUsage());
  const googleApp = makeStore<GoogleApp>({
    clientId: "",
    hasClientSecret: false,
    newClientSecret: "",
  });

  return {
    async listRoutingPeople() {
      return structuredClone(SEED_PEOPLE);
    },
    async loadRouting(personEmail) {
      const routing = routingByEmail.get(personEmail);
      if (!routing) throw new Error(`No routing for ${personEmail}`);
      return structuredClone(routing);
    },
    async saveRouting(personEmail, routing) {
      if (!routingByEmail.has(personEmail)) {
        throw new Error(`No routing for ${personEmail}`);
      }
      routingByEmail.set(personEmail, structuredClone(routing));
      return structuredClone(routing);
    },
    loadFeedback: feedback.load,
    saveFeedback: feedback.save,
    readReportPicture: async (_reportKey, pictureKey) =>
      `data:image/svg+xml,${encodeURIComponent(MOCK_PICTURES[pictureKey] ?? "")}`,
    // Nobody else files a report in the mock.
    watchFeedback: () => () => {},
    async readWaitingReports(shownKeys) {
      const { reports } = await feedback.load();
      return {
        reportKeys: reports.map((one) => one.reportKey),
        newReports: reports.filter((one) => !shownKeys.includes(one.reportKey)),
      };
    },
    async sendFeedback(report) {
      await takeOffList(report.reportKey);
      return {
        sent: true,
        issueLink: `https://github.com/${report.repository}/issues/1`,
      };
    },
    addFeedbackPictures: async () => ({
      issueLink: `https://github.com/${FEEDBACK_REPOSITORY}/issues/1`,
    }),
    readFilledInIssue: async (report) => ({
      link: `https://github.com/${report.repository}/issues/new`,
    }),
    markFeedbackReported: takeOffList,
    leaveFeedbackPicturesOut: takeOffList,
    readGithubToken: githubToken.load,
    // The mock takes every token, and keeps none.
    saveGithubToken: () =>
      githubToken.save({
        check: "works",
        login: "alex-example",
        repository: FEEDBACK_REPOSITORY,
      }),
    removeGithubToken: () =>
      githubToken.save({ check: "not_set", repository: FEEDBACK_REPOSITORY }),
    loadWallpapers: wallpapers.load,
    // The fake server gives what was made a key of its own, as the real one does.
    saveWallpapers: (next) =>
      wallpapers.save({
        ...next,
        galleries: next.galleries.map((gallery) => ({
          ...gallery,
          galleryKey: gallery.galleryKey.replace("new-", "stored-"),
          pictures: gallery.pictures.map((picture) => ({
            ...picture,
            pictureKey: picture.pictureKey.replace("new-", "stored-"),
          })),
        })),
      }),
    // The fake's pictures have an address of their own.
    readWallpaperPicture: async () => undefined,
    async removeWallpaperGallery(galleryKey) {
      await wallpapers.change((current) => ({
        ...current,
        galleries: current.galleries.filter(
          (gallery) => gallery.galleryKey !== galleryKey,
        ),
      }));
    },
    loadBackups: backups.load,
    saveBackups: backups.save,
    removeBackupCopy: (copyKey) =>
      backups.change((current) => ({
        ...current,
        copies: current.copies.filter((copy) => copy.copyKey !== copyKey),
      })),
    loadTimers: timers.load,
    loadLists: lists.load,
    loadMailboxes: mailboxes.load,
    tryMailSignIn: async () => "works",
    async saveMailbox({ newAppPassword, ...draft }) {
      const mailboxKey =
        draft.mailboxKey ?? newKey().replace("new-", "stored-");
      const stored: Mailbox = {
        ...draft,
        mailboxKey,
        hasAppPassword: draft.hasAppPassword || newAppPassword !== "",
      };
      const watched = await mailboxes.change((current) => ({
        ...current,
        mailboxes: draft.mailboxKey
          ? current.mailboxes.map((one) =>
              one.mailboxKey === mailboxKey ? stored : one,
            )
          : [...current.mailboxes, stored],
      }));
      return { watched, mailboxKey };
    },
    saveHouseholdKeptDays: (keptForDays) =>
      mailboxes.change((current) => ({
        ...current,
        mailboxes: current.mailboxes.map((one) =>
          one.ownerPersonId === null ? { ...one, keptForDays } : one,
        ),
      })),
    removeMailbox: (mailboxKey) =>
      mailboxes.change((current) => ({
        ...current,
        mailboxes: current.mailboxes.filter(
          (one) => one.mailboxKey !== mailboxKey,
        ),
      })),
    loadClipboard: clipboard.load,
    saveClipboard: clipboard.save,
    loadConversations: conversations.load,
    saveConversations: conversations.save,
    loadHome: home.load,
    // A saved zone is a chosen one.
    saveHome: (next) => home.save({ ...next, zoneFromDevice: false }),
    loadLiveInformation: liveInformation.load,
    saveLiveInformation: ({ newOpenweatherKey, ...next }) =>
      liveInformation.save({
        ...next,
        newOpenweatherKey: "",
        hasOpenweatherKey: next.hasOpenweatherKey || newOpenweatherKey !== "",
      }),
    testLiveInformation: async (kind) => ({
      works: true,
      line:
        kind === "weather"
          ? "It is 7 °C in Utrecht now."
          : "The search server answers.",
    }),
    findTowns: async (nameStart) =>
      SEED_TOWNS.filter((town) =>
        town.townName.toLowerCase().startsWith(nameStart.toLowerCase()),
      ),
    loadGoogleApp: googleApp.load,
    saveGoogleApp: ({ clientId, hasClientSecret, newClientSecret }) =>
      googleApp.save({
        clientId,
        hasClientSecret:
          clientId !== "" && (hasClientSecret || newClientSecret !== ""),
        newClientSecret: "",
      }),
    testGoogleApp: async () => ({
      works: true,
      line: "Google knows this client ID.",
    }),
    loadUsage: usage.load,
    saveUsage: ({ newCartesiaAdminKey, ...next }) =>
      usage.change((current) => ({
        ...current,
        settings: {
          ...next,
          newCartesiaAdminKey: "",
          hasCartesiaAdminKey:
            next.hasCartesiaAdminKey || newCartesiaAdminKey !== "",
        },
      })),
  };
}

import {
  Banner,
  Button,
  Chip,
  Field,
  Link,
  List,
  ListColumn,
  type PictureFile,
  ReportPictureView,
  Row,
  SettingsGroup,
  SettingsLine,
  Surface,
} from "@heem/ui";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { type OpenItemProps, useOpenItem } from "../../useOpenItem";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type {
  FeaturesInterface,
  FeedbackReport,
  FeedbackReports,
  SentIssue,
  WaitingReports,
} from "./features";
import { keptFeedbackEdits } from "./feedbackEdits";
import {
  AskSheet,
  canSendWith,
  GithubTokenGroup,
  useGithubToken,
  wasTypingToken,
} from "./GithubToken";
import { type DraftState, useDraft } from "./useDraft";

const KIND_WORDS = { bug: "Bug report", idea: "Suggestion" } as const;

/** What the server keeps of an edited title and of edited words. */
const TITLE_CHARS_MAX = 200;
const WORDS_CHARS_MAX = 4_000;

/** The file of each picture of the report, read once: a picture never changes. */
function usePictureFiles(
  { reportKey, pictures }: FeedbackReport,
  read: Sending["readPicture"],
): ReadonlyMap<string, PictureFile> {
  const [files, setFiles] = useState<ReadonlyMap<string, PictureFile>>(
    new Map(),
  );
  const asked = useRef(new Set<string>());
  useEffect(() => {
    for (const { pictureKey } of pictures) {
      if (asked.current.has(pictureKey)) continue;
      asked.current.add(pictureKey);
      const show = (file: PictureFile) =>
        setFiles((before) => new Map(before).set(pictureKey, file));
      read(reportKey, pictureKey).then(
        (src) => show({ src }),
        () => show("failed"),
      );
    }
  }, [reportKey, pictures, read]);
  return files;
}

/**
 * The issue exactly as it will be filed. The admin may change its title and
 * words, and remove facts, pictures and log lines.
 */
function IssuePreview(props: {
  report: FeedbackReport;
  sending: Sending;
  onChange: (next: FeedbackReport) => void;
}) {
  const { report, sending, onChange } = props;
  // What is on its way or gone does not change any more.
  const editable =
    report.sendState === "waiting" && sending.sendingKey !== report.reportKey;
  const pictureFiles = usePictureFiles(report, sending.readPicture);
  // Nothing goes out that the admin could not see.
  const [drawn, setDrawn] = useState<ReadonlySet<string>>(new Set());
  const allPicturesShown = report.pictures.every(({ pictureKey }) =>
    drawn.has(pictureKey),
  );
  // The device chip follows the device fact: it goes when the fact is removed.
  const deviceName = report.attachedFacts.find(
    (fact) => fact.label === "Device",
  )?.value;
  return (
    <div className="flex min-w-0 flex-col gap-4">
      <Surface className="flex flex-col gap-3 px-4 py-4">
        <div className="flex flex-wrap items-center gap-2">
          <Chip kind={report.kind === "bug" ? "danger" : "accent"}>
            {KIND_WORDS[report.kind]}
          </Chip>
          {deviceName ? <Chip>{deviceName}</Chip> : null}
          <Chip>{`From ${report.senderName}`}</Chip>
        </div>
        {editable ? (
          <>
            <Field
              label="Title"
              value={report.title}
              maxLength={TITLE_CHARS_MAX}
              onValueChange={(title) => onChange({ ...report, title })}
            />
            <Field
              label="Words"
              multiline
              value={report.words}
              maxLength={WORDS_CHARS_MAX}
              onValueChange={(words) => onChange({ ...report, words })}
              hint="The issue says what stands here. What the person wrote is kept at home."
            />
          </>
        ) : (
          <>
            <h2 className="type-heading m-0 [overflow-wrap:anywhere]">
              {report.title}
            </h2>
            <p className="type-body m-0 whitespace-pre-wrap [overflow-wrap:anywhere]">
              {report.words}
            </p>
          </>
        )}
      </Surface>
      {report.pictures.length > 0 ? (
        <SettingsGroup
          heading={`Pictures (${report.pictures.length})`}
          sentence={
            editable
              ? "They go into the repository with the issue, only while it is private, and stay in its history. Remove one that should not go."
              : undefined
          }
        >
          <ul className="m-0 flex list-none flex-col gap-4 px-4 py-4">
            {report.pictures.map(({ pictureKey, width, height }) => {
              const name = `Picture ${Number(pictureKey.split("-")[1]) + 1}`;
              return (
                <li
                  key={pictureKey}
                  className="flex min-w-0 flex-col items-start gap-2"
                >
                  <ReportPictureView
                    name={name}
                    width={width}
                    height={height}
                    file={pictureFiles.get(pictureKey)}
                    onDrawn={() =>
                      setDrawn((before) => new Set(before).add(pictureKey))
                    }
                  />
                  {editable ? (
                    <Button
                      kind="quiet"
                      size="small"
                      aria-label={`Remove ${name.toLowerCase()}`}
                      onClick={() =>
                        onChange({
                          ...report,
                          pictures: report.pictures.filter(
                            (one) => one.pictureKey !== pictureKey,
                          ),
                        })
                      }
                    >
                      Remove
                    </Button>
                  ) : null}
                </li>
              );
            })}
          </ul>
        </SettingsGroup>
      ) : null}
      <SettingsGroup
        heading="Attached automatically"
        sentence={
          editable
            ? "Remove a fact that should not be in the issue."
            : undefined
        }
      >
        <List kind="inset">
          {report.attachedFacts.map((fact) => (
            <Row
              key={fact.factKey}
              title={fact.label}
              description={fact.value}
              wrapDescription
              end={
                editable ? (
                  <Button
                    kind="quiet"
                    size="small"
                    aria-label={`Remove the fact ${fact.label}`}
                    onClick={() =>
                      onChange({
                        ...report,
                        attachedFacts: report.attachedFacts.filter(
                          (one) => one.factKey !== fact.factKey,
                        ),
                      })
                    }
                  >
                    Remove
                  </Button>
                ) : null
              }
            />
          ))}
        </List>
      </SettingsGroup>
      <SettingsGroup
        heading={`Recent logs (${report.logLines.length})`}
        sentence={
          editable
            ? "[app] is the device, [server] is home. Remove single lines, or all of them."
            : undefined
        }
      >
        {report.logLines.length === 0 ? (
          <SettingsLine>
            <span className="type-body text-text-2">No logs attached.</span>
          </SettingsLine>
        ) : (
          <>
            <List kind="inset">
              {report.logLines.map((line) => (
                <Row
                  key={line.lineKey}
                  title={line.text}
                  wrapTitle
                  end={
                    editable ? (
                      <Button
                        kind="quiet"
                        size="small"
                        aria-label={`Remove the log line ${line.text}`}
                        onClick={() =>
                          onChange({
                            ...report,
                            logLines: report.logLines.filter(
                              (one) => one.lineKey !== line.lineKey,
                            ),
                          })
                        }
                      >
                        Remove
                      </Button>
                    ) : null
                  }
                />
              ))}
            </List>
            {editable ? (
              <SettingsLine>
                <div>
                  <Button
                    size="small"
                    onClick={() => onChange({ ...report, logLines: [] })}
                  >
                    Remove all logs
                  </Button>
                </div>
              </SettingsLine>
            ) : null}
          </>
        )}
      </SettingsGroup>
      <SendPart
        report={report}
        sending={sending}
        allPicturesShown={allPicturesShown}
      />
    </div>
  );
}

/** A link that opens GitHub, and only GitHub, beside the panel. */
function GithubLink(props: { href: string; children: ReactNode }) {
  if (!props.href.startsWith("https://github.com/")) return null;
  return (
    <Link href={props.href} target="_blank" rel="noopener noreferrer">
      {props.children}
    </Link>
  );
}

/** Take an empty tab to a page of GitHub, which does not learn where from. */
function goTo(tab: Window | null, link: string) {
  if (!link.startsWith("https://github.com/"))
    throw new Error("The address of the issue is not on GitHub.");
  if (!tab)
    throw new Error(
      "The browser did not open a new page. Allow it here, and press again.",
    );
  tab.opener = null;
  const step = tab.document.createElement("a");
  step.href = link;
  step.rel = "noreferrer";
  tab.document.body.append(step);
  step.click();
}

/**
 * How the report gets to GitHub: with the admin's token from here, or without
 * one through GitHub's own page with the report filled in.
 */
function SendPart(props: {
  report: FeedbackReport;
  sending: Sending;
  allPicturesShown: boolean;
}) {
  const { report, sending, allPicturesShown } = props;
  const { canSend, tokenKnown, unsaved, sendingKey, onSend, onAddToken } =
    sending;
  const markReported = (
    <Button
      size="small"
      disabled={sendingKey !== undefined}
      onClick={() => sending.onMarkReported(report)}
    >
      Mark as reported
    </Button>
  );
  if (report.sendState === "sent") {
    return (
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        {report.issueLink ? (
          <Button kind="primary" disabled>
            Sent to GitHub
          </Button>
        ) : null}
        <p role="status" className="type-body m-0">
          {report.issueLink ? (
            <>
              Issue created.{" "}
              <GithubLink href={report.issueLink}>Open issue</GithubLink>
            </>
          ) : (
            "Marked as reported."
          )}
        </p>
        {report.picturesProblem ? (
          <>
            <p className="type-label m-0 w-full text-text-2 [overflow-wrap:anywhere]">
              The pictures are not in the issue: {report.picturesProblem}.
            </p>
            <div className="flex flex-wrap gap-2">
              <Button
                size="small"
                disabled={!canSend || sendingKey !== undefined}
                waiting={sendingKey === report.reportKey}
                onClick={() => sending.onAddPictures(report)}
              >
                Try the pictures again
              </Button>
              <Button
                size="small"
                disabled={sendingKey !== undefined}
                onClick={() => sending.onLeavePicturesOut(report)}
              >
                Leave them out
              </Button>
            </div>
          </>
        ) : null}
      </div>
    );
  }
  if (report.sendState === "uncertain") {
    return (
      <div className="type-label flex flex-col items-start gap-2 text-text-2">
        <p className="m-0">
          It is not certain whether the issue was created. Look on GitHub. It is
          not sent again from here.
        </p>
        <GithubLink href={`https://github.com/${report.repository}/issues`}>
          Open the issues
        </GithubLink>
        <p className="m-0 pt-2">Is it there?</p>
        {markReported}
      </div>
    );
  }
  if (report.sendState === "sending") {
    return (
      <p className="type-label m-0 text-text-2">This report is being sent.</p>
    );
  }
  const saveFirst = unsaved ? (
    <p className="type-label m-0 text-text-2">Save your changes first.</p>
  ) : allPicturesShown ? null : (
    <p className="type-label m-0 text-text-2">
      You can send it once every picture shows.
    </p>
  );
  const whoReads = (
    <p className="type-label m-0 text-text-2 [overflow-wrap:anywhere]">
      Everyone who can open {report.repository} can read the issue.
    </p>
  );
  if (canSend || !tokenKnown) {
    return (
      <div className="flex flex-col items-start gap-2">
        <Button
          kind="primary"
          disabled={!canSend || saveFirst !== null || sendingKey !== undefined}
          waiting={sendingKey === report.reportKey}
          onClick={() => onSend(report)}
        >
          Send to GitHub
        </Button>
        {saveFirst ?? whoReads}
      </div>
    );
  }
  return (
    <div className="flex flex-col items-start gap-2">
      <Button kind="primary" onClick={onAddToken}>
        Add your GitHub token
      </Button>
      {saveFirst ?? (
        <>
          <p className="type-label m-0 text-text-2">
            Or send this one without a token. GitHub opens with the report
            filled in. A long report is cut
            {report.pictures.length > 0
              ? ", and the pictures do not go along"
              : ""}
            .
          </p>
          {whoReads}
          <Button size="small" onClick={() => sending.onOpenGithub(report)}>
            Open on GitHub
          </Button>
          <p className="type-label m-0 pt-2 text-text-2">
            Did you create the issue there?
          </p>
          {markReported}
        </>
      )}
    </div>
  );
}

/** What the page knows about sending. */
export type Sending = {
  canSend: boolean;
  /** Whether there is a token that works has been read. */
  tokenKnown: boolean;
  /** Something is changed and not saved: what goes out is what is stored. */
  unsaved: boolean;
  /** The report that is being sent now. */
  sendingKey?: string;
  onSend: (report: FeedbackReport) => void;
  onAddToken: () => void;
  readPicture: FeaturesInterface["readReportPicture"];
  /** Open GitHub's page for a new issue with the report filled in. */
  onOpenGithub: (report: FeedbackReport) => void;
  onMarkReported: (report: FeedbackReport) => void;
  /** Try again to put the pictures of a sent report into its issue. */
  onAddPictures: (report: FeedbackReport) => void;
  /** Leave the issue without them. */
  onLeavePicturesOut: (report: FeedbackReport) => void;
};

/** The second line of a report in the list. */
function listWords(report: FeedbackReport): string {
  if (report.sendState === "sent") {
    if (report.picturesProblem) return "Sent without its pictures";
    return report.issueLink ? "Sent to GitHub" : "Marked as reported";
  }
  return `${KIND_WORDS[report.kind]} from ${report.senderName} · ${report.sentOn}`;
}

/** The reports on the left, the issue preview of the chosen one on the right. */
export function FeedbackView({
  draft,
  onChange,
  sending,
  item,
  onItemChange,
}: ViewProps<FeedbackReports> & { sending: Sending } & OpenItemProps) {
  const [chosenKey, setChosenKey] = useOpenItem({ item, onItemChange });
  // With none chosen the first one shows. It stays when a newer one comes in
  // above it.
  const [firstKey, setFirstKey] = useState<string>();
  const reportOf = (key?: string) =>
    draft.reports.find((one) => one.reportKey === key);
  // One that is chosen and gone shows no other in its place: its buttons would
  // be there for a report nobody asked for.
  const report =
    chosenKey === undefined
      ? (reportOf(firstKey) ?? draft.reports[0])
      : reportOf(chosenKey);
  const shownFirst = chosenKey === undefined ? report?.reportKey : undefined;
  useEffect(() => setFirstKey(shownFirst), [shownFirst]);
  return (
    // At the width of a phone (the frame's 599 px) the list stacks above the preview.
    <div className="flex min-w-0 gap-4 max-[599px]:flex-col">
      <ListColumn
        className="max-[599px]:max-h-[240px] max-[599px]:w-full"
        title="Reports"
        emptyLine="No reports yet."
        groups={[
          {
            id: "reports",
            items: draft.reports.map((one) => ({
              id: one.reportKey,
              title: one.title,
              description: listWords(one),
            })),
          },
        ]}
        selectedId={report?.reportKey}
        onSelect={setChosenKey}
      />
      {report ? (
        <div className="min-w-0 flex-1">
          <IssuePreview
            key={report.reportKey}
            report={report}
            sending={sending}
            onChange={(next) =>
              onChange({
                ...draft,
                reports: draft.reports.map((one) =>
                  one.reportKey === next.reportKey ? next : one,
                ),
              })
            }
          />
        </div>
      ) : chosenKey !== undefined ? (
        // A notification leads here, also after the report was dealt with.
        <div className="min-w-0 flex-1">
          <Banner>That report is not waiting any more.</Banner>
        </div>
      ) : null}
    </div>
  );
}

/**
 * The reports of the page with what the server holds now: new ones come in at
 * their place, and ones that somebody else sent go. A report that shows stays
 * as it is, with its edits. One this page sent, or is sending, stays too.
 */
export function withWaiting(
  shown: FeedbackReport[],
  waiting: WaitingReports,
  busyKey?: string,
): FeedbackReport[] {
  const stays = (one: FeedbackReport) =>
    one.sendState === "sent" || one.reportKey === busyKey;
  const kept = shown.filter(
    (one) => stays(one) || waiting.reportKeys.includes(one.reportKey),
  );
  const added = waiting.newReports.filter(
    (one) => !kept.some((other) => other.reportKey === one.reportKey),
  );
  return [...added, ...kept];
}

/** Reads the new reports when the server says that the list changed. */
function useNewReports(
  features: FeaturesInterface,
  state: DraftState<FeedbackReports>,
  busyKey: { current: string | undefined },
) {
  const { saved, saving, applyToBoth } = state;
  const [changes, setChanges] = useState(0);
  useEffect(
    () => features.watchFeedback(() => setChanges((count) => count + 1)),
    [features],
  );
  const shown = useRef(saved);
  shown.current = saved;
  const loaded = saved !== undefined;
  useEffect(() => {
    // A save ends with its own read, which would undo this one.
    if (changes === 0 || !loaded || saving) return;
    let stopped = false;
    const keys = shown.current?.reports.map((one) => one.reportKey) ?? [];
    features.readWaitingReports(keys).then(
      (waiting) => {
        if (stopped) return;
        applyToBoth((value) => ({
          reports: withWaiting(value.reports, waiting, busyKey.current),
        }));
      },
      // The next change, or opening the page again, reads them.
      () => {},
    );
    return () => {
      stopped = true;
    };
  }, [features, changes, loaded, saving, applyToBoth, busyKey]);
}

export function FeedbackPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadFeedback(),
    (feedback) => features.saveFeedback(feedback),
    "",
    "features/feedback",
    false,
    keptFeedbackEdits,
  );
  const tokenState = useGithubToken(features, state.saved !== undefined);
  const [adding, setAdding] = useState(wasTypingToken);
  const [sendingKey, setSendingKey] = useState<string>();
  // The report that is sent or marked now. The server tells of it before it
  // answers, and then the report must not leave the page.
  const busyKey = useRef<string>(undefined);
  useNewReports(features, state, busyKey);
  // The report that is asked about before it is marked as reported.
  const [marking, setMarking] = useState<FeedbackReport>();

  // It stays on the page, and says beside its button what came of it.
  const showSent = (reportKey: string, issue: SentIssue = {}) =>
    state.applyToBoth((value) => ({
      reports: value.reports.map((one) =>
        one.reportKey === reportKey
          ? { ...one, sendState: "sent", ...issue }
          : one,
      ),
    }));

  const markReported = async (report: FeedbackReport) => {
    busyKey.current = report.reportKey;
    try {
      await features.markFeedbackReported(report.reportKey);
      state.clearProblem();
      showSent(report.reportKey);
      setMarking(undefined);
    } finally {
      busyKey.current = undefined;
    }
  };

  /** One thing at a time that the server does with a report. */
  const work = async ({ reportKey }: FeedbackReport, task: Promise<void>) => {
    setSendingKey(reportKey);
    busyKey.current = reportKey;
    state.clearProblem();
    try {
      await task;
    } catch (error) {
      state.showProblem(error);
    } finally {
      busyKey.current = undefined;
      setSendingKey(undefined);
    }
  };

  const send = async (report: FeedbackReport) => {
    const sent = await features.sendFeedback(report);
    if (sent.sent) {
      const { issueLink, picturesProblem } = sent;
      showSent(report.reportKey, { issueLink, picturesProblem });
    } else {
      showAsItIs(sent.report, sent.problem);
    }
  };

  const addPictures = async ({ reportKey }: FeedbackReport) => {
    const { issueLink, picturesProblem } =
      await features.addFeedbackPictures(reportKey);
    showSent(reportKey, { issueLink, picturesProblem });
  };

  const leavePicturesOut = async (report: FeedbackReport) => {
    await features.leaveFeedbackPicturesOut(report.reportKey);
    showSent(report.reportKey, { picturesProblem: undefined });
  };

  /** Does nothing while something else runs. */
  const start =
    (task: (report: FeedbackReport) => Promise<void>) =>
    (report: FeedbackReport) => {
      if (sendingKey === undefined) void work(report, task(report));
    };

  const showAsItIs = (now: FeedbackReport, problem: string) => {
    state.applyToBoth((value) => ({
      reports: value.reports.map((one) =>
        one.reportKey === now.reportKey ? now : one,
      ),
    }));
    state.showProblem(new Error(problem));
  };

  const openOnGithub = async (report: FeedbackReport) => {
    // Opened in the press itself: a browser stops a page that opens later.
    const tab = window.open("about:blank", "_blank");
    state.clearProblem();
    try {
      const issue = await features.readFilledInIssue(report);
      if ("link" in issue) goTo(tab, issue.link);
      else {
        tab?.close();
        showAsItIs(issue.report, issue.problem);
      }
    } catch (error) {
      tab?.close();
      state.showProblem(error);
    }
  };

  return (
    <FeaturePage
      path={["Feedback reports"]}
      title="Feedback reports"
      sentence="The issue as it will be filed. Change or remove what should not go with it."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <>
          {marking === undefined ? null : (
            <AskSheet
              title="Mark as reported?"
              confirm="Mark as reported"
              onConfirm={() => markReported(marking)}
              onClose={() => setMarking(undefined)}
            >
              The report counts as sent then. Heem sends nothing to GitHub.
            </AskSheet>
          )}
          <GithubTokenGroup
            features={features}
            state={tokenState}
            adding={adding}
            onAddingChange={setAdding}
          />
          <FeedbackView
            draft={draft}
            onChange={onChange}
            item={props.item}
            onItemChange={props.onItemChange}
            sending={{
              canSend: canSendWith(tokenState.token),
              tokenKnown: tokenState.token !== undefined,
              unsaved: state.changeCount > 0,
              sendingKey,
              onSend: start(send),
              onAddPictures: start(addPictures),
              onLeavePicturesOut: start(leavePicturesOut),
              readPicture: features.readReportPicture,
              onAddToken: () => setAdding(true),
              onOpenGithub: (report) => void openOnGithub(report),
              onMarkReported: setMarking,
            }}
          />
        </>
      )}
    </FeaturePage>
  );
}

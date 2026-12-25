import {
  Banner,
  Button,
  Chip,
  Link,
  List,
  ListColumn,
  Row,
  SettingsGroup,
  SettingsLine,
  Surface,
} from "@heem/ui";
import { type ReactNode, useState } from "react";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type {
  FeaturesInterface,
  FeedbackReport,
  FeedbackReports,
} from "./features";
import {
  canSendWith,
  GithubTokenGroup,
  useGithubToken,
  wasTypingToken,
} from "./GithubToken";
import { useDraft } from "./useDraft";

const KIND_WORDS = { bug: "Bug report", idea: "Suggestion" } as const;

/** The issue exactly as it will be filed. The admin may trim facts and logs. */
function IssuePreview(props: {
  report: FeedbackReport;
  sending: Sending;
  onChange: (next: FeedbackReport) => void;
}) {
  const { report, sending, onChange } = props;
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
        <h2 className="type-heading m-0">{report.title}</h2>
        <p className="type-body m-0">{report.words}</p>
        <p className="type-label m-0 text-text-2">
          The words are the person's own. They cannot be changed here.
        </p>
      </Surface>
      <SettingsGroup
        heading="Attached automatically"
        sentence="Remove a fact that should not be in the issue."
      >
        <List kind="inset">
          {report.attachedFacts.map((fact) => (
            <Row
              key={fact.factKey}
              title={fact.label}
              description={fact.value}
              end={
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
              }
            />
          ))}
        </List>
      </SettingsGroup>
      <SettingsGroup
        heading={`Recent logs (${report.logLines.length})`}
        sentence="A short excerpt. Remove single lines, or all of them."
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
                  end={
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
                  }
                />
              ))}
            </List>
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
          </>
        )}
      </SettingsGroup>
      <SendPart report={report} sending={sending} />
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

/**
 * How the report gets to GitHub: with the admin's token from here, or without
 * one through GitHub's own page with the report filled in.
 */
function SendPart(props: { report: FeedbackReport; sending: Sending }) {
  const { report, sending } = props;
  const { canSend, tokenKnown, unsaved, sendingKey, onSend, onAddToken } =
    sending;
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
  ) : null;
  if (canSend || !tokenKnown) {
    return (
      <div className="flex flex-col items-start gap-2">
        <Button
          kind="primary"
          disabled={!canSend || unsaved || sendingKey !== undefined}
          waiting={sendingKey === report.reportKey}
          onClick={() => onSend(report)}
        >
          Send to GitHub
        </Button>
        {saveFirst ?? (
          <p className="type-label m-0 text-text-2">
            {report.repository} is public: everyone can read the issue.
          </p>
        )}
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
            filled in. A long log is cut. The report stays in this list.
          </p>
          <GithubLink href={report.newIssueLink}>Open on GitHub</GithubLink>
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
  /** Something is removed and not saved: what goes out is what is stored. */
  unsaved: boolean;
  /** The report that is being sent now. */
  sendingKey?: string;
  onSend: (report: FeedbackReport) => void;
  onAddToken: () => void;
};

/** The reports on the left, the issue preview of the chosen one on the right. */
export function FeedbackView({
  draft,
  onChange,
  sending,
}: ViewProps<FeedbackReports> & { sending: Sending }) {
  const [chosenKey, setChosenKey] = useState<string>();
  const report =
    draft.reports.find((one) => one.reportKey === chosenKey) ??
    draft.reports[0];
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
              description: `${KIND_WORDS[one.kind]} from ${one.senderName} · ${one.sentOn}`,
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
      ) : null}
    </div>
  );
}

export function FeedbackPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadFeedback(),
    (feedback) => features.saveFeedback(feedback),
  );
  const tokenState = useGithubToken(features, state.saved !== undefined);
  const [adding, setAdding] = useState(wasTypingToken);
  const [sendingKey, setSendingKey] = useState<string>();
  const [issueLink, setIssueLink] = useState<string>();

  const send = async (report: FeedbackReport) => {
    if (sendingKey !== undefined) return;
    setSendingKey(report.reportKey);
    setIssueLink(undefined);
    state.clearProblem();
    try {
      const sent = await features.sendFeedback(report);
      if ("issueLink" in sent) {
        setIssueLink(sent.issueLink);
        state.applyToBoth((value) => ({
          reports: value.reports.filter(
            (one) => one.reportKey !== report.reportKey,
          ),
        }));
      } else {
        state.applyToBoth((value) => ({
          reports: value.reports.map((one) =>
            one.reportKey === report.reportKey ? sent.report : one,
          ),
        }));
        state.showProblem(new Error(sent.problem));
      }
    } catch (error) {
      state.showProblem(error);
    } finally {
      setSendingKey(undefined);
    }
  };

  return (
    <FeaturePage
      path={["Feedback reports"]}
      title="Feedback reports"
      sentence="The issue as it will be filed. Trim what should not go with it."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <>
          {issueLink === undefined ? null : (
            <Banner
              action={<GithubLink href={issueLink}>Open issue</GithubLink>}
            >
              The issue was created.
            </Banner>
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
            sending={{
              canSend: canSendWith(tokenState.token),
              tokenKnown: tokenState.token !== undefined,
              unsaved: state.changeCount > 0,
              sendingKey,
              onSend: (report) => void send(report),
              onAddToken: () => setAdding(true),
            }}
          />
        </>
      )}
    </FeaturePage>
  );
}

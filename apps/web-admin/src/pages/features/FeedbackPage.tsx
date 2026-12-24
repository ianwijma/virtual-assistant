import {
  Button,
  Chip,
  List,
  ListColumn,
  Row,
  SettingsGroup,
  SettingsLine,
  Surface,
} from "@heem/ui";
import { useState } from "react";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type {
  FeaturesInterface,
  FeedbackReport,
  FeedbackReports,
} from "./features";
import { useDraft } from "./useDraft";

const KIND_WORDS = { bug: "Bug report", idea: "Suggestion" } as const;

/** The issue exactly as it will be filed. The admin may trim facts and logs. */
function IssuePreview(props: {
  report: FeedbackReport;
  githubTokenSet: boolean;
  onChange: (next: FeedbackReport) => void;
}) {
  const { report, githubTokenSet, onChange } = props;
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
      <div className="flex flex-col items-start gap-2">
        <Button kind="primary" disabled={!githubTokenSet}>
          Send to GitHub
        </Button>
        {githubTokenSet ? null : (
          <p className="type-label m-0 text-text-2">
            Add your GitHub token to send reports. Without it this stays off.
          </p>
        )}
      </div>
    </div>
  );
}

/** The reports on the left, the issue preview of the chosen one on the right. */
export function FeedbackView({ draft, onChange }: ViewProps<FeedbackReports>) {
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
            githubTokenSet={draft.githubTokenSet}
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
  return (
    <FeaturePage
      path={["Feedback reports"]}
      title="Feedback reports"
      sentence="The issue as it will be filed. Trim what should not go with it."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => <FeedbackView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}

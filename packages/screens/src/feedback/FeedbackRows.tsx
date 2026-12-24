import type { FeedbackKind } from "@heem/bridge";
import {
  Banner,
  Row,
  RowChevron,
  SettingsGroup,
  WaitingToSend,
} from "@heem/ui";

/** The two rows of the group "Feedback". The settings search reads them too. */
export const feedbackRows: readonly {
  kind: FeedbackKind;
  title: string;
  description: string;
}[] = [
  {
    kind: "bug_report",
    title: "Report a bug",
    description: "Something does not work",
  },
  {
    kind: "suggestion",
    title: "Suggest a feature",
    description: "Something you would like",
  },
];

const sentWords: Record<FeedbackKind, string> = {
  bug_report: "Bug report sent. An admin looks at it first.",
  suggestion: "Suggestion sent. An admin looks at it first.",
};

export type FeedbackRowsProps = {
  onOpen: (kind: FeedbackKind) => void;
  /** The kind that was just sent: its line shows above the group. */
  sent?: FeedbackKind;
  /** The kinds with a report that waits for home. */
  waiting?: readonly FeedbackKind[];
  /** The rows to show, for a search. Left out, both. */
  shown?: readonly FeedbackKind[];
};

/** The group "Feedback" of the settings. Each row opens its own page. */
export function FeedbackRows({
  onOpen,
  sent,
  waiting = [],
  shown,
}: FeedbackRowsProps) {
  return (
    <div className="flex w-full min-w-[0] flex-col gap-4">
      {sent ? <Banner>{sentWords[sent]}</Banner> : null}
      <SettingsGroup heading="Feedback">
        {feedbackRows
          .filter((row) => !shown || shown.includes(row.kind))
          .map((row) => (
            <Row
              key={row.kind}
              title={row.title}
              description={
                waiting.includes(row.kind) ? <WaitingToSend /> : row.description
              }
              end={<RowChevron />}
              onClick={() => onOpen(row.kind)}
            />
          ))}
      </SettingsGroup>
    </div>
  );
}

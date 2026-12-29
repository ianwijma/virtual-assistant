import { Bug, Globe, Lightbulb, Lock, X } from "@heem/assets/icons";
import { type ReactNode, useState } from "react";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { BackLink, Link } from "../../../core/link/Link";
import { RowTime } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { Sheet } from "../../frames/sheet/Sheet";
import { type PictureFile, ReportPictureView } from "./ReportPictureView";

/** One attached fact or log line, the removed ones too. */
export type FeedbackAttachment = {
  position: number;
  attachment_kind: "fact" | "log_line";
  /** The name of a fact. */
  label?: string;
  attachment_text: string;
  is_removed: boolean;
};

/** One picture a person added, the removed ones too. */
export type FeedbackPicture = {
  picture_position: number;
  /** In pixels. */
  width: number;
  height: number;
  is_removed: boolean;
};

export type FeedbackPreviewProps = {
  report_kind: "bug_report" | "suggestion";
  title: string;
  /** The person's own words. Shown as plain characters. */
  words: string;
  filed_by_name: string;
  device_type?: string;
  /** When it was filed, in words. */
  filedAtWords: string;
  /** Where the issue goes, as `owner/name`. */
  repository: string;
  report_attachments: readonly FeedbackAttachment[];
  report_pictures?: readonly FeedbackPicture[];
  /** The file of each picture that was read, by its position. */
  pictureFiles?: ReadonlyMap<number, PictureFile>;
  onSetPictureRemoved?: (position: number, isRemoved: boolean) => void;
  report_status: "waiting_for_review" | "sending" | "sent";
  has_github_token: boolean;
  /** A send ended without saying whether the issue was made. */
  is_send_uncertain?: boolean;
  /** Open the repository's issues, to look for a send that is uncertain. */
  onOpenRepository?: () => void;
  issue_url?: string;
  /** Why the pictures of a sent report are not in its issue. */
  pictures_problem?: string;
  /** Try again to put them there. */
  onAddPictures?: () => void;
  /** A change is on its way to the server: nothing else can be pressed. */
  busy?: boolean;
  /** The issue is being created. */
  sending?: boolean;
  /** What to tell the admin, such as why the issue was not created. */
  notice?: string;
  onRemove: (position: number) => void;
  onRestore: (position: number) => void;
  onRemoveLogs: () => void;
  /** Take back the last step that removed log lines. Left out: no Undo. */
  onUndoLogs?: () => void;
  /** Go and add a GitHub token. Left out: there is no button for it. */
  onAddToken?: () => void;
  onCreate: () => void;
  /** Open the created issue. Left out: there is no button for it. */
  onOpenIssue?: () => void;
  onClose: () => void;
};

/** How many log lines the report shows before the logs are opened. */
const excerptLines = 4;

// Text from someone else: its own line breaks, and no word runs out of the box.
const plainText = "whitespace-pre-wrap [overflow-wrap:anywhere]";

function RemovedNote({
  words,
  onUndo,
}: {
  words: string;
  onUndo?: () => void;
}) {
  return (
    <div className="flex min-h-control-sm items-center gap-2 type-label text-text-2">
      <span>{words}</span>
      {onUndo ? <Link onClick={onUndo}>Undo</Link> : null}
    </div>
  );
}

function Line({ icon, children }: { icon: ReactNode; children: ReactNode }) {
  return (
    <div className="flex items-start gap-2 type-label text-text-2">
      <span className="mt-[1px] flex flex-none [&>svg]:size-icon-sm!">
        {icon}
      </span>
      <span className="min-w-[0]">{children}</span>
    </div>
  );
}

/**
 * A report as the issue will be, in a sheet, for the admin who reviews it:
 * the person's words, what the app attached and the recent logs, which can be
 * removed, where it goes, and Create issue. "Open" shows the logs in full in
 * place of the report.
 */
export function FeedbackPreview({
  report_kind,
  title,
  words,
  filed_by_name,
  device_type,
  filedAtWords,
  repository,
  report_attachments,
  report_pictures = [],
  pictureFiles,
  onSetPictureRemoved,
  report_status,
  has_github_token,
  is_send_uncertain,
  onOpenRepository,
  issue_url,
  pictures_problem,
  onAddPictures,
  busy,
  sending,
  notice,
  onRemove,
  onRestore,
  onRemoveLogs,
  onUndoLogs,
  onAddToken,
  onCreate,
  onOpenIssue,
  onClose,
}: FeedbackPreviewProps) {
  const [logsOpen, setLogsOpen] = useState(false);
  const editable = report_status === "waiting_for_review";
  const locked = busy || sending;
  const facts = report_attachments.filter(
    (attachment) => attachment.attachment_kind === "fact",
  );
  const logs = report_attachments.filter(
    (attachment) => attachment.attachment_kind === "log_line",
  );
  const keptFacts = facts.filter((fact) => !fact.is_removed);
  const keptLogs = logs.filter((line) => !line.is_removed);
  const removedLines = logs.length - keptLogs.length;
  // Nothing goes out that the admin could not see.
  const [drawn, setDrawn] = useState<ReadonlySet<number>>(new Set());
  const allPicturesShown = report_pictures.every(
    (picture) => picture.is_removed || drawn.has(picture.picture_position),
  );
  const bug = report_kind === "bug_report";

  if (logsOpen && keptLogs.length > 0) {
    return (
      <Sheet
        label="Recent logs"
        onClose={onClose}
        className="max-h-[85%]!"
        title={
          <span className="flex flex-col items-start gap-2">
            <BackLink autoFocus onClick={() => setLogsOpen(false)}>
              Report
            </BackLink>
            <span className="type-heading">Recent logs</span>
          </span>
        }
        actions={
          editable ? (
            <div className="flex flex-col items-center gap-3">
              <div role="status" className="type-label text-text empty:hidden">
                {notice}
              </div>
              <Button
                kind="danger"
                disabled={locked}
                onClick={() => {
                  setLogsOpen(false);
                  onRemoveLogs();
                }}
              >
                Remove all logs
              </Button>
            </div>
          ) : undefined
        }
      >
        <ul className="m-0 flex list-none flex-col p-0">
          {keptLogs.map((line, index) => (
            <li
              key={line.position}
              className="flex min-h-control-sm items-center gap-2 rounded-sm px-2 text-text-2 focus-within:bg-control focus-within:text-text hover:bg-control hover:text-text"
            >
              <span
                className={cx("type-mono min-w-[0] flex-1 py-1", plainText)}
              >
                {line.attachment_text}
              </span>
              {editable ? (
                <Button
                  kind="quiet"
                  size="small"
                  iconOnly
                  aria-label={`Remove line ${index + 1}: ${line.attachment_text}`}
                  disabled={locked}
                  onClick={() => onRemove(line.position)}
                >
                  <Icon icon={X} small />
                </Button>
              ) : null}
            </li>
          ))}
        </ul>
      </Sheet>
    );
  }

  return (
    <Sheet
      onClose={onClose}
      title={
        <>
          <Icon icon={bug ? Bug : Lightbulb} />
          <span>{bug ? "Bug report" : "Suggestion"}</span>
          <RowTime className="ml-auto">{filedAtWords}</RowTime>
        </>
      }
      actions={
        <div className="flex flex-col gap-3">
          {report_status === "sent" ? (
            <>
              <Line icon={<Globe aria-hidden />}>
                <span className="font-semibold text-text">Issue created.</span>{" "}
                {issue_url ? (
                  <span className="[overflow-wrap:anywhere]">{issue_url}</span>
                ) : null}
              </Line>
              <div role="status" className="type-label text-text empty:hidden">
                {pictures_problem ? (
                  <p className="m-0 [overflow-wrap:anywhere]">
                    The pictures are not in the issue: {pictures_problem}.
                  </p>
                ) : null}
                {notice}
              </div>
              {pictures_problem && onAddPictures ? (
                <Button
                  size="large"
                  block
                  waiting={sending}
                  disabled={!has_github_token || busy}
                  onClick={onAddPictures}
                >
                  Try the pictures again
                </Button>
              ) : null}
              {onOpenIssue ? (
                <Button size="large" block onClick={onOpenIssue}>
                  Open issue
                </Button>
              ) : null}
            </>
          ) : is_send_uncertain ? (
            <>
              <Line icon={<Globe aria-hidden />}>
                <span className="[overflow-wrap:anywhere]" role="status">
                  <span className="font-semibold text-text">
                    It is not certain whether the issue was created.
                  </span>{" "}
                  Look in {repository} on GitHub. It is not sent again from
                  here.
                </span>
              </Line>
              {onOpenRepository ? (
                <Button size="large" block onClick={onOpenRepository}>
                  Open the repository
                </Button>
              ) : null}
            </>
          ) : (
            <>
              <Line icon={<Globe aria-hidden />}>
                <span className="font-semibold text-text [overflow-wrap:anywhere]">
                  {repository}
                </span>
                . Filed under your GitHub account.
              </Line>
              {!has_github_token ? (
                <Line icon={<Lock aria-hidden />}>
                  {onAddToken
                    ? "You need a GitHub token to send this on. You add it in the admin panel. This report stays here."
                    : "You have no GitHub token, so you can read this report but not send it on."}
                </Line>
              ) : null}
              <div role="status" className="empty:hidden">
                {notice ??
                  (report_status === "sending" && !sending
                    ? "This report is being sent."
                    : null)}
              </div>
              {!has_github_token && onAddToken ? (
                <Button
                  kind="primary"
                  size="large"
                  block
                  disabled={busy}
                  onClick={onAddToken}
                >
                  Add your token
                </Button>
              ) : (
                <Button
                  kind="primary"
                  size="large"
                  block
                  waiting={sending}
                  disabled={
                    !has_github_token || !editable || busy || !allPicturesShown
                  }
                  onClick={onCreate}
                >
                  Create issue
                </Button>
              )}
            </>
          )}
        </div>
      }
    >
      <div className="flex min-w-[0] flex-none flex-col gap-2 rounded-md border border-line border-solid bg-control p-3">
        <div className="flex flex-wrap gap-1">
          <Chip kind="accent">{bug ? "Bug" : "Suggestion"}</Chip>
          {device_type ? <Chip>{device_type}</Chip> : null}
          <Chip>From {filed_by_name}</Chip>
        </div>
        <h2 className={cx("type-heading m-0 text-text", plainText)}>{title}</h2>
        <p className={cx("type-body m-0 text-text", plainText)}>{words}</p>
        {facts.length > 0 ? (
          <>
            <hr className="m-0 w-full border-0 border-line border-t border-solid" />
            <span className="type-caption text-text-2 uppercase tracking-[0.04em]!">
              Attached automatically
            </span>
            {keptFacts.length > 0 ? (
              <dl className="type-mono m-0 grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3">
                {keptFacts.map((fact) => (
                  <div
                    key={fact.position}
                    className="col-span-full grid min-h-control-sm grid-cols-subgrid items-center"
                  >
                    <dt className="text-text-2">{fact.label}</dt>
                    <dd className={cx("m-0 text-text", plainText)}>
                      {fact.attachment_text}
                    </dd>
                    {editable ? (
                      <Button
                        kind="quiet"
                        size="small"
                        iconOnly
                        aria-label={`Remove ${fact.label}`}
                        disabled={locked}
                        onClick={() => onRemove(fact.position)}
                      >
                        <Icon icon={X} small />
                      </Button>
                    ) : null}
                  </div>
                ))}
              </dl>
            ) : null}
            {facts
              .filter((fact) => fact.is_removed)
              .map((fact) => (
                <RemovedNote
                  key={fact.position}
                  words={`${fact.label} removed.`}
                  onUndo={
                    editable && !locked
                      ? () => onRestore(fact.position)
                      : undefined
                  }
                />
              ))}
          </>
        ) : null}
        {report_pictures.length > 0 ? (
          <>
            <hr className="m-0 w-full border-0 border-line border-t border-solid" />
            <span className="type-label text-text-2">
              Pictures. They go into the repository with the issue, only while
              it is private, and stay in its history.
            </span>
            {report_pictures.map(
              ({ picture_position: position, ...picture }) =>
                picture.is_removed ? (
                  <RemovedNote
                    key={position}
                    words={`Picture ${position + 1} removed.`}
                    onUndo={
                      editable && !locked
                        ? () => onSetPictureRemoved?.(position, false)
                        : undefined
                    }
                  />
                ) : (
                  <div key={position} className="flex items-start gap-2">
                    <div className="min-w-[0] flex-1">
                      <ReportPictureView
                        name={`Picture ${position + 1}`}
                        width={picture.width}
                        height={picture.height}
                        file={pictureFiles?.get(position)}
                        onDrawn={() =>
                          setDrawn((before) => new Set(before).add(position))
                        }
                      />
                    </div>
                    {editable ? (
                      <Button
                        kind="quiet"
                        size="small"
                        iconOnly
                        aria-label={`Remove picture ${position + 1}`}
                        disabled={locked}
                        onClick={() => onSetPictureRemoved?.(position, true)}
                      >
                        <Icon icon={X} small />
                      </Button>
                    ) : null}
                  </div>
                ),
            )}
          </>
        ) : null}
        {keptLogs.length > 0 ? (
          <>
            <div className="flex min-h-control-sm items-center gap-2 type-label text-text-2">
              <span>
                Recent logs, {keptLogs.length}{" "}
                {keptLogs.length === 1 ? "line" : "lines"}
              </span>
              <Button
                kind="quiet"
                size="small"
                className="ml-auto"
                aria-label="Open the logs"
                disabled={locked}
                onClick={() => setLogsOpen(true)}
              >
                Open
              </Button>
            </div>
            <pre className={cx("type-mono m-0 text-text-2", plainText)}>
              {keptLogs
                .slice(-excerptLines)
                .map((line) => line.attachment_text)
                .join("\n")}
            </pre>
          </>
        ) : null}
        {removedLines > 0 ? (
          <RemovedNote
            words={
              keptLogs.length === 0
                ? "Logs removed."
                : `${removedLines} ${removedLines === 1 ? "line" : "lines"} removed.`
            }
            onUndo={editable && !locked ? onUndoLogs : undefined}
          />
        ) : null}
      </div>
    </Sheet>
  );
}

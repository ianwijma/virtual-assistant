import type { Bridge, Envelope, ReportPreviewed } from "@heem/bridge";
import { Button, FeedbackPreview, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useRef, useState } from "react";

/** How long an answer is waited for, in milliseconds. */
const answerWaitMs = 20_000;
/** GitHub may take longer to create an issue. */
const sendWaitMs = 60_000;

const unreachableWords = "Cannot reach home right now.";

type Answer = Envelope | "lost";

/** The answer of the server, or "lost" when none comes. */
async function ask(
  bridge: Bridge,
  request: () => Promise<Envelope>,
  waitMs = answerWaitMs,
): Promise<Answer> {
  let stop = () => {};
  const lost = new Promise<"lost">((resolve) => {
    const timer = setTimeout(() => resolve("lost"), waitMs);
    const unsubscribe = bridge.on("session.connect_failed", () =>
      resolve("lost"),
    );
    stop = () => {
      clearTimeout(timer);
      unsubscribe();
    };
  });
  try {
    return await Promise.race([request(), lost]);
  } catch {
    return "lost";
  } finally {
    stop();
  }
}

function refusal(answer: Answer): { reason?: string; detail?: string } {
  return answer !== "lost" && answer.type === "admin.refused"
    ? (answer.body as { reason: string; detail?: string })
    : {};
}

/** The line for an answer after which there is nothing to show. */
function goneLine(answer: Answer): string | undefined {
  if (answer === "lost") return undefined;
  if (answer.type === "permission.denied")
    return "Only an admin can see this report.";
  if (refusal(answer).reason === "not_found")
    return "This report is no longer there.";
  return undefined;
}

function filedAtWords(filedAt: number): string {
  return new Date(filedAt)
    .toLocaleString("en-GB", {
      weekday: "short",
      hour: "2-digit",
      minute: "2-digit",
    })
    .replace(",", "");
}

export type FeedbackReportSheetProps = {
  bridge: Bridge;
  reportKey: string;
  open: boolean;
  onClose: () => void;
};

/**
 * The preview of one report, read from the server. Nothing is sent before
 * Create issue is pressed; what the sheet shows is what the server holds, read
 * again after every change. The server checks at every message who may ask.
 */
export function FeedbackReportSheet({
  bridge,
  reportKey,
  open,
  onClose,
}: FeedbackReportSheetProps) {
  const [report, setReport] = useState<ReportPreviewed>();
  /** The one line shown in place of the report. */
  const [line, setLine] = useState<string>();
  const [notice, setNotice] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [sending, setSending] = useState(false);
  const [linkCopied, setLinkCopied] = useState(false);
  // One change or send at a time, also between two presses of one frame.
  const working = useRef(false);

  /** Read the report again. Returns what was read. */
  const load = async (): Promise<ReportPreviewed | undefined> => {
    const answer = await ask(bridge, () =>
      bridge.request("feedback.preview", { report_key: reportKey }),
    );
    if (answer !== "lost" && answer.type === "feedback.previewed") {
      const body = answer.body as ReportPreviewed;
      setReport(body);
      setLine(undefined);
      return body;
    }
    const gone = goneLine(answer);
    if (gone) setReport(undefined);
    const words =
      gone ??
      (answer === "lost" ? unreachableWords : "The report could not be read.");
    setLine(words);
    setNotice(words);
    return undefined;
  };

  useEffect(() => {
    void load();
  }, []);

  const work = async (task: () => Promise<void>) => {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setNotice(undefined);
    try {
      await task();
    } finally {
      working.current = false;
      setBusy(false);
      setSending(false);
    }
  };

  /** One change to the report. False when the server did not make it. */
  const change = async (request: () => Promise<Envelope>) => {
    const answer = await ask(bridge, request);
    if (answer !== "lost" && answer.type === "feedback.edited") return true;
    const gone = goneLine(answer);
    if (gone) {
      setReport(undefined);
      setLine(gone);
    } else {
      setNotice(
        answer === "lost" ? unreachableWords : "The report was not changed.",
      );
    }
    return false;
  };

  const edit = (request: () => Promise<Envelope>) =>
    void work(async () => {
      if (await change(request)) await load();
    });

  const restore = (position: number) => () =>
    bridge.request("feedback.restore_attachment", {
      report_key: reportKey,
      position: position as never,
    });

  // "Remove all logs" is undone in one message. Lines removed one by one are
  // still removed after it, and are put back each on its own.
  const restoreLogs = () =>
    void work(async () => {
      const put = await change(() =>
        bridge.request("feedback.restore_logs", { report_key: reportKey }),
      );
      if (!put) return;
      const read = await load();
      const left =
        read?.report_attachments.filter(
          (attachment) =>
            attachment.attachment_kind === "log_line" && attachment.is_removed,
        ) ?? [];
      if (left.length === 0) return;
      for (const attachment of left) {
        if (!(await change(restore(attachment.position)))) break;
      }
      await load();
    });

  const create = () =>
    void work(async () => {
      if (!report) return;
      setSending(true);
      const answer = await ask(
        bridge,
        () =>
          bridge.request("feedback.send", {
            report_key: reportKey,
            review_revision: report.review_revision,
            previewed_repository: report.repository,
          }),
        sendWaitMs,
      );
      if (answer === "lost") {
        setNotice(
          "No answer from home. Open the report again to see whether it was sent.",
        );
        return;
      }
      if (answer.type === "feedback.sent") {
        setReport({
          ...report,
          report_status: "sent",
          issue_url: (answer.body as { issue_url: string }).issue_url,
        });
        return;
      }
      const gone = goneLine(answer);
      if (gone) {
        setReport(undefined);
        setLine(gone);
        return;
      }
      const { reason, detail } = refusal(answer);
      if (reason === "already_sent") {
        await load();
      } else if (reason === "report_changed") {
        await load();
        setNotice("The report changed. Read it again before you create it.");
      } else if (reason === "no_git_hub_token") {
        setReport({ ...report, has_github_token: false });
      } else {
        setNotice(
          detail
            ? `${detail.charAt(0).toUpperCase()}${detail.slice(1)}`
            : "The issue was not created.",
        );
      }
    });

  const copyLink = async () => {
    if (!report?.issue_url) return;
    try {
      await navigator.clipboard.writeText(report.issue_url);
      setLinkCopied(true);
    } catch {
      // The address stays on the sheet to be read.
    }
  };

  return (
    <SheetLayer open={open} onDismiss={onClose}>
      {report ? (
        <FeedbackPreview
          {...report}
          filedAtWords={filedAtWords(Number(report.filed_at))}
          busy={busy}
          sending={sending}
          notice={notice}
          linkCopied={linkCopied}
          onRemove={(position) =>
            edit(() =>
              bridge.request("feedback.remove_attachment", {
                report_key: reportKey,
                position: position as never,
              }),
            )
          }
          onRestore={(position) => edit(restore(position))}
          onRemoveLogs={() =>
            edit(() =>
              bridge.request("feedback.remove_logs", { report_key: reportKey }),
            )
          }
          onRestoreLogs={restoreLogs}
          onCreate={create}
          onCopyLink={() => void copyLink()}
          onClose={onClose}
        />
      ) : (
        <Sheet
          title="Report"
          onClose={onClose}
          actions={
            line === unreachableWords ? (
              <Button
                onClick={() => {
                  setNotice(undefined);
                  void load();
                }}
              >
                Try again
              </Button>
            ) : undefined
          }
        >
          <p role="status" className="type-body m-0 text-text-2">
            {line ?? "Reading the report…"}
          </p>
        </Sheet>
      )}
    </SheetLayer>
  );
}

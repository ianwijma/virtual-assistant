import type {
  Bridge,
  Envelope,
  ReportPictureRead,
  ReportPreviewed,
  ReportSent,
} from "@heem/bridge";
import {
  Button,
  FeedbackPreview,
  type PictureFile,
  Sheet,
  SheetLayer,
  useCardHost,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";

/** How long an answer is waited for, in milliseconds. */
const answerWaitMs = 20_000;
/** GitHub may take longer to create an issue, and to store its pictures. */
const sendWaitMs = 90_000;
/** The four pictures of a report come one after the other, also on a slow line. */
export const PICTURES_WAIT_MS = 240_000;

/** A picture the server gave, as an address a page can show. */
export const pictureAddress = (read: ReportPictureRead) =>
  `data:image/jpeg;base64,${read.picture_base64}`;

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
  /** Open the page to add a GitHub token. Gives a sentence when that failed. */
  onAddToken?: () => Promise<string | undefined>;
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
  onAddToken,
  onClose,
}: FeedbackReportSheetProps) {
  const [report, setReport] = useState<ReportPreviewed>();
  /** The one line shown in place of the report. */
  const [line, setLine] = useState<string>();
  const [notice, setNotice] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [sending, setSending] = useState(false);
  const { openUrl } = useCardHost();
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

  // The file of a place never changes, so each is read once.
  const [pictureFiles, setPictureFiles] = useState<
    ReadonlyMap<number, PictureFile>
  >(new Map());
  const picturesAsked = useRef(new Set<number>());
  const pictures = report?.report_pictures;
  useEffect(() => {
    for (const { picture_position } of pictures ?? []) {
      if (picturesAsked.current.has(picture_position)) continue;
      picturesAsked.current.add(picture_position);
      void ask(
        bridge,
        () =>
          bridge.request("feedback.read_picture", {
            report_key: reportKey,
            picture_position,
          }),
        PICTURES_WAIT_MS,
      ).then((answer) => {
        const read = answer !== "lost" && answer.type === "feedback.picture";
        const file: PictureFile = read
          ? { src: pictureAddress(answer.body as ReportPictureRead) }
          : "failed";
        setPictureFiles((before) =>
          new Map(before).set(picture_position, file),
        );
      });
    }
  }, [bridge, reportKey, pictures]);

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

  // The token is added in the browser, while the report stays here. Coming
  // back to this window reads the report again, and with it the token.
  const withoutToken = open && report?.has_github_token === false;
  const readAgain = useRef(() => {});
  readAgain.current = () => void work(async () => void (await load()));
  useEffect(() => {
    if (!withoutToken) return;
    const onFocus = () => readAgain.current();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [withoutToken]);
  const addToken =
    onAddToken &&
    (() =>
      void work(async () => {
        const problem = await onAddToken();
        if (problem) setNotice(problem);
      }));

  /** One change to the report. False when the server did not make it. */
  const change = async (request: () => Promise<Envelope>) => {
    const answer = await ask(bridge, request);
    if (answer !== "lost" && answer.type === "feedback.edited") return true;
    const gone = goneLine(answer);
    if (gone) {
      setReport(undefined);
      setLine(gone);
    } else {
      // What is listed afterwards is what the server holds.
      await load();
      const { reason } = refusal(answer);
      setNotice(
        answer === "lost"
          ? "No answer from home. Check what is listed before you create the issue."
          : reason === "report_changed"
            ? "Someone else changed this report, so nothing was done. This is how it is now."
            : reason === "already_sent"
              ? "This report is being sent or was sent, so nothing was changed."
              : "That was not done. What is listed is still in the report.",
      );
    }
    return false;
  };

  const edit = (request: () => Promise<Envelope>) =>
    void work(async () => {
      if (await change(request)) await load();
    });

  // Every change names the revision on the sheet: a report that someone else
  // changed since takes none.
  const shown = () => ({
    report_key: reportKey,
    review_revision: Number(report?.review_revision),
  });

  const restore = (position: number) => () =>
    bridge.request("feedback.restore_attachment", { ...shown(), position });

  // One Undo takes back one step, as the server names it: "Remove all logs",
  // or one line. A line removed before "Remove all logs" stays removed.
  const step = report?.log_undo;
  const undoLogs =
    step &&
    (() =>
      edit(
        step.step === "all_logs"
          ? () => bridge.request("feedback.restore_logs", shown())
          : restore(Number(step.position)),
      ));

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
        // Without a fresh read there is no button to press again.
        if (!(await load())) setReport(undefined);
        else setNotice("No answer from home. This is how the report is now.");
        return;
      }
      if (answer.type === "feedback.sent") {
        const { issue_url, pictures_problem } = answer.body as ReportSent;
        setReport({
          ...report,
          report_status: "sent",
          issue_url,
          pictures_problem,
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
        // The server says whether it is certain that nothing was made.
        const read = await load();
        if (!read) setReport(undefined);
        else if (!read.is_send_uncertain) {
          setNotice(
            detail
              ? `${detail.charAt(0).toUpperCase()}${detail.slice(1)}`
              : "The issue was not created.",
          );
        }
      }
    });

  const addPictures = () =>
    void work(async () => {
      if (!report) return;
      setSending(true);
      const answer = await ask(
        bridge,
        () =>
          bridge.request("feedback.add_pictures", { report_key: reportKey }),
        sendWaitMs,
      );
      if (answer !== "lost" && answer.type === "feedback.sent") {
        const { pictures_problem } = answer.body as ReportSent;
        setReport({ ...report, pictures_problem });
        return;
      }
      // What the server holds now says whether they are there.
      if ((await load()) && answer === "lost") {
        setNotice("No answer from home. This is how the report is now.");
      }
    });

  // Only an https address the server gave is opened, and only for a press.
  const issueUrl = report?.issue_url;
  const openIssue =
    openUrl && issueUrl?.startsWith("https://")
      ? () => openUrl(issueUrl)
      : undefined;
  const repository = report?.repository;
  const openRepository =
    openUrl && repository
      ? () => openUrl(`https://github.com/${repository}/issues`)
      : undefined;

  return (
    <SheetLayer open={open} onDismiss={onClose}>
      {report ? (
        <FeedbackPreview
          {...report}
          filedAtWords={filedAtWords(Number(report.filed_at))}
          busy={busy}
          sending={sending}
          notice={notice}
          onRemove={(position) =>
            edit(() =>
              bridge.request("feedback.remove_attachment", {
                ...shown(),
                position,
              }),
            )
          }
          onRestore={(position) => edit(restore(position))}
          onRemoveLogs={() =>
            edit(() => bridge.request("feedback.remove_logs", shown()))
          }
          pictureFiles={pictureFiles}
          onSetPictureRemoved={(picture_position, is_removed) =>
            edit(() =>
              bridge.request("feedback.set_picture_removed", {
                ...shown(),
                picture_position,
                is_removed,
              }),
            )
          }
          onUndoLogs={undoLogs}
          onAddToken={addToken}
          onCreate={create}
          onAddPictures={addPictures}
          onOpenIssue={openIssue}
          onOpenRepository={openRepository}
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

// @vitest-environment jsdom

import type { Bridge, Envelope, Notification } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { useFeedbackReview } from "./useFeedbackReview";

afterEach(cleanup);

// jsdom has no matchMedia; the components ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

/** A server with one report; `changedOnce` refuses the first send as changed. */
function server({ changedOnce = false, token = { set: true } } = {}) {
  const sent: [string, Record<string, unknown>][] = [];
  let removed = false;
  let revision = 0;
  let refuse = changedOnce;
  const answer = (type: string, body: unknown): Envelope => ({
    type,
    id: 1,
    body,
  });
  const bridge = {
    request: async (type: string, body: Record<string, unknown>) => {
      sent.push([type, body]);
      if (type === "feedback.preview") {
        return answer("feedback.previewed", {
          repository: "home/reports",
          title: "Timer stays silent",
          body: "",
          review_revision: revision,
          report_kind: "bug_report",
          filed_by_name: "a member",
          filed_at: 0,
          words: "<img src=x> [open](http://example.org)",
          report_attachments: [
            {
              position: 0,
              attachment_kind: "fact",
              label: "Platform",
              attachment_text: "linux",
              is_removed: removed,
            },
          ],
          report_status: "waiting_for_review",
          has_github_token: token.set,
        });
      }
      if (type === "feedback.send") {
        if (refuse) {
          refuse = false;
          revision += 1;
          return answer("admin.refused", { reason: "report_changed" });
        }
        return answer("feedback.sent", {
          issue_url: "https://github.com/home/reports/issues/7",
        });
      }
      removed = type === "feedback.remove_attachment";
      revision += 1;
      return answer("feedback.edited", {});
    },
    on: () => () => {},
  } as unknown as Bridge;
  const sends = () => sent.filter(([type]) => type === "feedback.send");
  return { bridge, sent, sends };
}

function Row({
  bridge,
  reportKey,
  onAddToken,
}: {
  bridge: Bridge;
  reportKey?: string;
  onAddToken?: () => Promise<string | undefined>;
}) {
  const review = useFeedbackReview(bridge, true, onAddToken);
  const notification = {
    notification_id: "n",
    feedback_report_key: reportKey,
  } as Notification;
  return (
    <ReducedMotionProvider reduced>
      <button type="button" onClick={() => review.openReport(notification)}>
        Row
      </button>
      {review.reviewButton(notification)}
      {review.sheet}
    </ReducedMotionProvider>
  );
}

test("a notification without a report key opens nothing", () => {
  const { bridge, sent } = server();
  render(<Row bridge={bridge} />);
  fireEvent.click(screen.getByText("Row"));
  expect(screen.queryByText("Review")).toBeNull();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(sent).toEqual([]);
});

test("without a token: go and add one, and the report is still here after", async () => {
  const token = { set: false };
  const { bridge } = server({ token });
  let problem: string | undefined = "The server did not answer in time.";
  const onAddToken = vi.fn(async () => problem);
  render(<Row bridge={bridge} reportKey="r" onAddToken={onAddToken} />);
  fireEvent.click(screen.getByText("Review"));
  fireEvent.click(await screen.findByLabelText("Remove Platform"));
  await screen.findByText("Platform removed.");

  fireEvent.click(screen.getByText("Add your token"));
  await screen.findByText("The server did not answer in time.");
  problem = undefined;
  fireEvent.click(screen.getByText("Add your token"));
  await waitFor(() => expect(onAddToken).toHaveBeenCalledTimes(2));

  token.set = true;
  await waitFor(() => {
    fireEvent.focus(window);
    expect(screen.getByRole("button", { name: "Create issue" })).toBeTruthy();
  });
  expect(screen.getByText("Platform removed.")).toBeTruthy();
});

test("remove, undo and send once", async () => {
  const { bridge, sends } = server();
  render(<Row bridge={bridge} reportKey="r" />);
  fireEvent.click(screen.getByText("Review"));
  // The reporter's words are characters, not a picture or a link.
  await screen.findByText("<img src=x> [open](http://example.org)");
  expect(document.querySelector("img, a")).toBeNull();

  fireEvent.click(screen.getByLabelText("Remove Platform"));
  await screen.findByText("Platform removed.");
  expect(screen.queryByText("linux")).toBeNull();
  fireEvent.click(screen.getByText("Undo"));
  await screen.findByText("linux");
  expect(sends()).toEqual([]);

  const create = screen.getByRole("button", { name: "Create issue" });
  fireEvent.click(create);
  fireEvent.click(create);
  await screen.findByText("https://github.com/home/reports/issues/7");
  expect(sends()).toEqual([
    [
      "feedback.send",
      {
        report_key: "r",
        review_revision: 2,
        previewed_repository: "home/reports",
      },
    ],
  ]);
});

test("a report that changed meanwhile is read again and not sent", async () => {
  const { bridge, sent, sends } = server({ changedOnce: true });
  render(<Row bridge={bridge} reportKey="r" />);
  fireEvent.click(screen.getByText("Review"));
  fireEvent.click(await screen.findByRole("button", { name: "Create issue" }));
  await screen.findByText(
    "The report changed. Read it again before you create it.",
  );
  expect(sent.map(([type]) => type)).toEqual([
    "feedback.preview",
    "feedback.send",
    "feedback.preview",
  ]);
  fireEvent.click(screen.getByRole("button", { name: "Create issue" }));
  await waitFor(() => expect(sends()).toHaveLength(2));
  expect(sends()[1]?.[1]).toMatchObject({ review_revision: 1 });
});

test("one Undo takes back the last step only", async () => {
  const sent: string[] = [];
  const line = (position: number, is_removed: boolean) => ({
    position,
    attachment_kind: "log_line",
    attachment_text: `line ${position}`,
    is_removed,
  });
  const bridge = {
    request: async (type: string) => {
      sent.push(type);
      const undone = sent.includes("feedback.restore_logs");
      return type === "feedback.preview"
        ? {
            type: "feedback.previewed",
            body: {
              repository: "home/reports",
              title: "Timer",
              words: "Timer",
              filed_at: 0,
              report_status: "waiting_for_review",
              has_github_token: true,
              // Line 1 was removed on its own, before all logs were.
              report_attachments: [line(1, true), line(2, !undone)],
              log_undo: undone
                ? { step: "one_line", position: 1 }
                : { step: "all_logs" },
            },
          }
        : { type: "feedback.edited", body: {} };
    },
    on: () => () => {},
  } as unknown as Bridge;
  render(<Row bridge={bridge} reportKey="r" />);
  fireEvent.click(screen.getByText("Review"));
  fireEvent.click(await screen.findByText("Undo"));
  await screen.findByText("1 line removed.");
  expect(sent).toEqual([
    "feedback.preview",
    "feedback.restore_logs",
    "feedback.preview",
  ]);
});

// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { FeedbackPage } from "./FeedbackPage";
import { createFakeFeaturesInterface } from "./features";
import { createServerFeaturesInterface } from "./serverFeatures";

// jsdom has no matchMedia and no ResizeObserver; the rows and the sheet ask.
beforeAll(() => {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

const show = (features: ReturnType<typeof createFakeFeaturesInterface>) =>
  render(
    <HeemIconProvider>
      <FeedbackPage features={features} />
    </HeemIconProvider>,
  );

/** jsdom draws no pictures: say that these are drawn. */
const drawPictures = async (...names: string[]) => {
  for (const name of names)
    fireEvent.load(await screen.findByRole("img", { name }));
};

it("adds a token, which is never kept in the browser, and sends a report", async () => {
  const fake = createFakeFeaturesInterface();
  const saveGithubToken = vi
    .fn(fake.saveGithubToken)
    .mockRejectedValueOnce(new Error("GitHub does not know this token."));
  const user = userEvent.setup();
  show({ ...fake, saveGithubToken });

  await user.click(
    await screen.findByRole("button", { name: "Add your GitHub token" }),
  );
  await user.type(screen.getByLabelText("Token"), "ghp_wrong");
  expect(JSON.stringify({ ...sessionStorage })).not.toContain("ghp_wrong");
  await user.click(screen.getByRole("button", { name: "Save token" }));
  await screen.findByText("GitHub does not know this token.");
  // The field is empty again: what was typed is gone.
  expect(screen.getByLabelText("Token")).toHaveProperty("value", "");

  await user.type(screen.getByLabelText("Token"), " ghp_right ");
  await user.click(screen.getByRole("button", { name: "Save token" }));
  await screen.findByText("Your token works");
  expect(saveGithubToken).toHaveBeenLastCalledWith("ghp_right");
  expect(JSON.stringify({ ...sessionStorage })).not.toContain("ghp_");

  await drawPictures("Picture 1", "Picture 2");
  await user.click(screen.getByRole("button", { name: "Send to GitHub" }));
  // The report stays, and says beside its button that the issue is there.
  const link = await screen.findByRole("link", { name: "Open issue" });
  expect(link.getAttribute("href")).toContain("/issues/1");
  const button = screen.getByRole("button", { name: "Sent to GitHub" });
  expect(button.parentElement?.contains(link)).toBe(true);
  expect(
    screen.getByRole("heading", { name: /kitchen tablet does not wake/ }),
  ).toBeDefined();
  expect(screen.queryByLabelText("Title")).toBeNull();
});

it("shows a report that comes in, and keeps the open one with its edits", async () => {
  const fake = createFakeFeaturesInterface();
  let tell = () => {};
  const [first, second] = (await fake.loadFeedback()).reports;
  if (!first || !second) throw new Error("no reports");
  const fresh = { ...first, reportKey: "fresh", title: "The oven beeps" };
  const user = userEvent.setup();
  show({
    ...fake,
    watchFeedback: (onChange) => {
      tell = onChange;
      return () => {};
    },
    // The second report was sent by somebody else.
    readWaitingReports: async () => ({
      reportKeys: ["fresh", first.reportKey],
      newReports: [fresh],
    }),
  });
  await user.type(await screen.findByLabelText("Title"), " at all");
  act(() => tell());
  await screen.findByText("The oven beeps");
  expect(screen.queryByText(second.title)).toBeNull();
  expect(screen.getByLabelText("Title")).toHaveProperty(
    "value",
    `${first.title} at all`,
  );
});

it("sends no picture that the admin could not see", async () => {
  const fake = createFakeFeaturesInterface();
  const user = userEvent.setup();
  show({
    ...fake,
    readGithubToken: () => fake.saveGithubToken("ghp_right"),
    readReportPicture: (reportKey, pictureKey) =>
      pictureKey === "picture-1"
        ? Promise.resolve("data:image/jpeg;base64,broken")
        : fake.readReportPicture(reportKey, pictureKey),
  });
  // The bytes of both are there, but only the first can be drawn.
  fireEvent.error(await screen.findByRole("img", { name: "Picture 2" }));
  await screen.findByText(/Picture 2 cannot be shown/);
  await screen.findByText("Your token works");
  const send = screen.getByRole("button", { name: "Send to GitHub" });
  expect(send).toHaveProperty("disabled", true);
  await screen.findByText("You can send it once every picture shows.");

  await user.click(screen.getByRole("button", { name: "Remove picture 2" }));
  await user.click(screen.getByRole("button", { name: "Save" }));
  // The first one came in, and is not drawn yet.
  await screen.findByText("You can send it once every picture shows.");
  expect(send).toHaveProperty("disabled", true);
  await drawPictures("Picture 1");
  expect(send).toHaveProperty("disabled", false);
});

it("tries the pictures of a sent report again, or leaves them out", async () => {
  const fake = createFakeFeaturesInterface();
  const [first, second] = (await fake.loadFeedback()).reports;
  if (!first || !second) throw new Error("no reports");
  const picturesProblem = "a/b is not private";
  const issueLink = "https://github.com/a/b/issues/7";
  const sent = { sendState: "sent", issueLink, picturesProblem } as const;
  const addFeedbackPictures = vi
    .fn(fake.addFeedbackPictures)
    .mockResolvedValueOnce({ issueLink, picturesProblem: "no answer" });
  const leaveFeedbackPicturesOut = vi.fn(async () => {});
  const user = userEvent.setup();
  show({
    ...fake,
    readGithubToken: () => fake.saveGithubToken("ghp_right"),
    loadFeedback: async () => ({
      reports: [
        { ...first, ...sent },
        { ...second, ...sent },
      ],
    }),
    addFeedbackPictures,
    leaveFeedbackPicturesOut,
  });
  await screen.findByText(/not in the issue: a\/b is not private\./);
  await screen.findByText("Your token works");
  const again = () =>
    user.click(screen.getByRole("button", { name: "Try the pictures again" }));
  await again();
  await screen.findByText(/not in the issue: no answer\./);
  await again();
  await vi.waitFor(() =>
    expect(screen.queryByText(/not in the issue/)).toBeNull(),
  );
  expect(addFeedbackPictures).toHaveBeenCalledWith(first.reportKey);

  await user.click(screen.getByText(second.title));
  await user.click(screen.getByRole("button", { name: "Leave them out" }));
  await vi.waitFor(() =>
    expect(screen.queryByText(/not in the issue/)).toBeNull(),
  );
  expect(leaveFeedbackPicturesOut).toHaveBeenCalledWith(second.reportKey);
});

it("a sent report whose pictures are missing is still listed", async () => {
  const listed = { filed_at: 0, status: "sent" };
  const { sent, features } = serverWith({
    "feedback.list": {
      type: "feedback.reports",
      body: {
        reports: [
          { ...listed, report_key: "whole", is_missing_pictures: false },
          { ...listed, report_key: "r1", is_missing_pictures: true },
        ],
      },
    },
    "feedback.preview": {
      type: "feedback.previewed",
      body: { ...PREVIEW, report_status: "sent", pictures_problem: "why" },
    },
    "feedback.add_pictures": {
      type: "feedback.sent",
      body: { issue_url: "https://github.com/a/b/issues/7" },
    },
  });
  const { reports } = await features.loadFeedback();
  expect(reports).toHaveLength(1);
  expect(reports[0]).toMatchObject({
    reportKey: "r1",
    sendState: "sent",
    picturesProblem: "why",
  });
  expect(await features.addFeedbackPictures("r1")).toEqual({
    issueLink: "https://github.com/a/b/issues/7",
  });
  expect(sent.at(-1)?.body).toEqual({ report_key: "r1" });
});

it("without a token, offers the filled in issue and marks the report", async () => {
  const user = userEvent.setup();
  const fake = createFakeFeaturesInterface();
  const [report] = (await fake.loadFeedback()).reports;
  if (!report) throw new Error("no report");
  // Another admin changed the report since this page read it.
  const readFilledInIssue = vi
    .fn(fake.readFilledInIssue)
    .mockResolvedValueOnce({
      report: { ...report, words: "Changed words" },
      problem: "The report changed.",
    });
  const tab = {
    document: document.implementation.createHTMLDocument(),
    close: vi.fn(),
  };
  const open = vi.spyOn(window, "open").mockReturnValue(tab as never);
  show({ ...fake, readFilledInIssue });
  await drawPictures("Picture 1", "Picture 2");
  const button = await screen.findByRole("button", { name: "Open on GitHub" });
  await user.click(button);
  await screen.findByText("The report changed.");
  expect(tab.close).toHaveBeenCalled();
  expect(tab.document.querySelector("a")).toBeNull();
  expect(screen.getByLabelText("Words")).toHaveProperty(
    "value",
    "Changed words",
  );
  // Shown as it is now, the next press opens it.
  await user.click(button);
  await vi.waitFor(() =>
    expect(tab.document.querySelector("a")?.href).toContain("/issues/new"),
  );
  open.mockRestore();

  await user.click(screen.getByRole("button", { name: "Mark as reported" }));
  // Asked first, in a sheet with a button of the same name.
  const sheet = within(await screen.findByRole("dialog"));
  await user.click(sheet.getByRole("button", { name: "Mark as reported" }));
  await screen.findByText("Marked as reported.");
  expect(screen.queryByRole("button", { name: "Open on GitHub" })).toBeNull();
});

const PREVIEW = {
  repository: "a/b",
  title: "Lights",
  written_title: "Lights",
  review_revision: 4,
  report_kind: "bug_report",
  filed_by_name: "a member",
  filed_at: 0,
  words: "They stay on.",
  report_attachments: [],
  report_pictures: [],
  report_status: "waiting_for_review",
  new_issue_link: "https://github.com/a/b/issues/new?title=Lights",
  is_send_uncertain: false,
};

/** A server that gives each message its answer. */
function serverWith(answers: Record<string, unknown>) {
  const sent: { type: string; body: unknown }[] = [];
  const bridge = {
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      return answers[type];
    },
    on: () => () => {},
  } as unknown as Bridge;
  return { sent, features: createServerFeaturesInterface(bridge) };
}

it("says why the server refused a token", async () => {
  const { features } = serverWith({
    "feedback.set_token": {
      type: "admin.refused",
      body: { reason: "token_lacks_right" },
    },
  });
  await expect(features.saveGithubToken("x")).rejects.toThrow(
    "pick that repository",
  );
});

it("a send names what was shown, and a refused one gives the report as it is now", async () => {
  const { sent, features } = serverWith({
    "feedback.list": {
      type: "feedback.reports",
      body: { reports: [{ report_key: "r1", filed_at: 0, status: "sending" }] },
    },
    "feedback.preview": { type: "feedback.previewed", body: PREVIEW },
    "feedback.send": {
      type: "admin.refused",
      body: { reason: "report_changed" },
    },
  });
  const [report] = (await features.loadFeedback()).reports;
  if (!report) throw new Error("no report");
  const result = await features.sendFeedback(report);
  expect(sent.find((one) => one.type === "feedback.send")?.body).toEqual({
    report_key: "r1",
    review_revision: 4,
    previewed_repository: "a/b",
  });
  expect(result).toMatchObject({
    sent: false,
    report: { reportKey: "r1", sendState: "waiting" },
  });

  // The link holds the words, so it is only given for the report as shown.
  expect(await features.readFilledInIssue(report)).toEqual({
    link: PREVIEW.new_issue_link,
  });
  const older = { ...report, shownRevision: 3 };
  expect(await features.readFilledInIssue(older)).not.toHaveProperty("link");
});

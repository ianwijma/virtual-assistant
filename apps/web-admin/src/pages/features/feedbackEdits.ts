import type { FeedbackReports } from "./features";
import type { KeptEdits } from "./useDraft";

/**
 * What was removed from one report, by key. Never the words of a report, so an
 * edit of the title or the words that is not saved is gone after a reload.
 */
type RemovedParts = {
  reportKey: string;
  shownRevision?: number;
  factKeys: string[];
  lineKeys: string[];
  pictureKeys: string[];
};

/** What the browser keeps of the Feedback page's draft. */
export const keptFeedbackEdits: KeptEdits<FeedbackReports, RemovedParts[]> = {
  editsOf(saved, draft) {
    const edits = saved.reports.flatMap((was): RemovedParts[] => {
      const now = draft.reports.find((one) => one.reportKey === was.reportKey);
      if (!now) return [];
      const facts = new Set(now.attachedFacts.map((one) => one.factKey));
      const lines = new Set(now.logLines.map((one) => one.lineKey));
      const factKeys = was.attachedFacts
        .map((one) => one.factKey)
        .filter((key) => !facts.has(key));
      const lineKeys = was.logLines
        .map((one) => one.lineKey)
        .filter((key) => !lines.has(key));
      const pictures = new Set(now.pictures.map((one) => one.pictureKey));
      const pictureKeys = was.pictures
        .map((one) => one.pictureKey)
        .filter((key) => !pictures.has(key));
      const count = factKeys.length + lineKeys.length + pictureKeys.length;
      if (count === 0) return [];
      const { reportKey, shownRevision } = was;
      return [{ reportKey, shownRevision, factKeys, lineKeys, pictureKeys }];
    });
    return edits.length > 0 ? edits : undefined;
  },
  putBack: (loaded, kept) => ({
    reports: loaded.reports.map((report) => {
      // In a report that somebody changed since, a key may name another line.
      const removed = kept.find(
        (one) =>
          one.reportKey === report.reportKey &&
          one.shownRevision === report.shownRevision,
      );
      if (!removed) return report;
      return {
        ...report,
        attachedFacts: report.attachedFacts.filter(
          (one) => !removed.factKeys.includes(one.factKey),
        ),
        logLines: report.logLines.filter(
          (one) => !removed.lineKeys.includes(one.lineKey),
        ),
        pictures: report.pictures.filter(
          (one) => !removed.pictureKeys.includes(one.pictureKey),
        ),
      };
    }),
  }),
};

import type { Bridge, Notification } from "@heem/bridge";
import { Button } from "@heem/ui";
import { type ReactNode, useState } from "react";
import { FeedbackReportSheet } from "./FeedbackReportSheet";

/**
 * Review of the reports on the desktop. A report's own notification names its
 * report only for an admin, so everyone else gets nothing here.
 */
export function useFeedbackReview(
  bridge: Bridge,
  enabled: boolean,
  /** Open the page to add a GitHub token. Gives a sentence when that failed. */
  onAddToken?: () => Promise<string | undefined>,
): {
  /** Open the report of a notification, when it names one. */
  openReport: (notification: Notification) => void;
  /** The Review button of a report's row. Undefined for other rows. */
  reviewButton: (notification: Notification) => ReactNode;
  /** The sheet. Draw it over the whole window. */
  sheet: ReactNode;
} {
  const [shown, setShown] = useState<{
    reportKey: string;
    open: boolean;
    at: number;
  }>();

  const openReport = (notification: Notification) => {
    const reportKey = notification.feedback_report_key;
    if (!enabled || !reportKey) return;
    // A new `at` reads the report afresh; a sheet that is open stays.
    setShown((before) =>
      before?.open && before.reportKey === reportKey
        ? before
        : { reportKey, open: true, at: (before?.at ?? 0) + 1 },
    );
  };

  return {
    openReport,
    reviewButton: (notification) =>
      enabled && notification.feedback_report_key ? (
        <Button
          kind="primary"
          size="small"
          onClick={(event) => {
            event.stopPropagation();
            openReport(notification);
          }}
        >
          Review
        </Button>
      ) : undefined,
    sheet: shown ? (
      // The empty layer of a closed sheet takes no touch.
      <div className="pointer-events-none fixed inset-[0px] z-[10] [&>*]:pointer-events-auto">
        <FeedbackReportSheet
          key={shown.at}
          bridge={bridge}
          reportKey={shown.reportKey}
          open={shown.open}
          onAddToken={onAddToken}
          onClose={() =>
            setShown((before) => before && { ...before, open: false })
          }
        />
      </div>
    ) : null,
  };
}

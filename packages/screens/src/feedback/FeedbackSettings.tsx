import type { Bridge, DeviceForm, FeedbackKind } from "@heem/bridge";
import { BackLink, Banner, PageHead, TopBar, TopDock, TopRoom } from "@heem/ui";
import { useEffect, useRef } from "react";
import { useQuietState } from "../quiet/quietState";
import { FeedbackRows, feedbackRows, sentWords } from "./FeedbackRows";
import { ReportForm } from "./ReportForm";
import { useFileFeedback } from "./useFileFeedback";

export type FeedbackSettingsProps = {
  bridge: Bridge;
  deviceForm: DeviceForm;
  /** The page of one report that is open, kept by the settings view. */
  page: FeedbackKind | undefined;
  onPageChange: (page: FeedbackKind | undefined) => void;
  /** The rows the settings show now: none while another group shows. */
  shown: readonly FeedbackKind[];
  /** False once the person left the settings: typed words are forgotten. */
  open?: boolean;
  /** False while the settings take no keys. */
  active?: boolean;
  /** Told which report has words or pictures that are not sent, none at first. */
  onUnsentChange?: (unsent: FeedbackKind | undefined) => void;
};

/** The page of a report stands in the settings, and not over the whole view. */
export const isReportInPage = (deviceForm: DeviceForm) =>
  deviceForm === "desktop" || deviceForm === "web_app";

/**
 * The group "Feedback" of the settings and the two pages behind its rows. It
 * stays mounted while the settings do, so typed words stay when a person goes
 * elsewhere in them and comes back.
 */
export function FeedbackSettings({
  bridge,
  deviceForm,
  page,
  onPageChange,
  shown,
  open = true,
  active = true,
  onUnsentChange,
}: FeedbackSettingsProps) {
  const {
    drafts,
    sent,
    change,
    addPictures,
    removePicture,
    send,
    clearSent,
    reset,
    leavePage,
  } = useFileFeedback(bridge, deviceForm);
  // One that is on its way is in the hands of the core.
  const unsent = feedbackRows
    .map((row) => row.kind)
    .find((kind) => {
      const { words, pictures, preparing, sending } = drafts[kind];
      const holdsInput =
        words.trim() !== "" || pictures.length > 0 || preparing === true;
      return holdsInput && !sending;
    });
  useEffect(() => onUnsentChange?.(unsent), [unsent, onUnsentChange]);
  // Also when the settings close the page themselves, or go away.
  useEffect(() => {
    if (!page) return;
    return leavePage;
  }, [page, leavePage]);
  // Read straight from the core, so it also holds in the launcher.
  const { waitingChanges } = useQuietState(bridge);
  const waiting = feedbackRows
    .map((row) => row.kind)
    .filter((kind) =>
      waitingChanges.some((change) => change.event_kind === `feedback.${kind}`),
    );
  const pageNow = useRef(page);
  pageNow.current = page;
  const title = feedbackRows.find((row) => row.kind === page)?.title;

  const openPage = (next: FeedbackKind | undefined) => {
    // A failure is of the page that is left; the words and pictures stay.
    if (page && !drafts[page].sending) change(page, { failure: undefined });
    clearSent();
    onPageChange(next);
  };

  // The line stays until another page shows.
  const rowsGone = shown.length === 0;
  useEffect(() => {
    if (rowsGone && !page) clearSent();
  }, [rowsGone, page, clearSent]);

  useEffect(() => {
    if (open) return;
    reset();
    onPageChange(undefined);
  }, [open, reset, onPageChange]);

  // Esc goes back from a page, before the settings view takes it to leave.
  const back = useRef(openPage);
  back.current = openPage;
  useEffect(() => {
    if (!page || !active) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      back.current(undefined);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [page, active]);

  const form = page ? (
    <ReportForm
      kind={page}
      {...drafts[page]}
      onWordsChange={(words) => change(page, { words })}
      onAddPictures={(added) => void addPictures(page, added)}
      onRemovePicture={(index) => removePicture(page, index)}
      onSend={() => {
        void send(page, drafts[page]).then((left) => {
          // Only the page that was sent closes.
          if (left && pageNow.current === page) onPageChange(undefined);
        });
      }}
    />
  ) : null;

  return (
    <div
      className={
        rowsGone && !page ? "hidden" : "flex w-full min-w-[0] flex-col"
      }
    >
      {/* Always here, also while a page shows: a screen reader announces
          what is put into a live region that was there before. */}
      <div role="status">
        {sent && !page ? (
          // The region around it announces, not the banner itself.
          <Banner role="none" className="mb-4">
            {sentWords[sent]}
          </Banner>
        ) : null}
      </div>
      {!page ? (
        <FeedbackRows onOpen={openPage} waiting={waiting} shown={shown} />
      ) : isReportInPage(deviceForm) ? (
        <div className="flex w-full flex-col gap-6">
          <BackLink className="self-start" onClick={() => openPage(undefined)}>
            Feedback
          </BackLink>
          <PageHead title={title ?? ""} />
          {form}
        </div>
      ) : (
        // On the phone the page is a page of its own, over the whole view.
        <div className="absolute inset-[0px] z-10 flex flex-col bg-bg">
          <TopDock className="pt-[calc(0.75rem+var(--safe-top,0px))]! pr-[var(--safe-right,0px)] pl-[var(--safe-left,0px)]">
            <div className="mx-3">
              <TopBar
                title={title ?? ""}
                backLabel="Settings"
                onBack={() => openPage(undefined)}
              />
            </div>
          </TopDock>
          <div className="min-h-[0] flex-1 overflow-y-auto pr-[calc(var(--s-3)+var(--safe-right,0px))] pb-[calc(var(--s-3)+var(--safe-bottom,0px))] pl-[calc(var(--s-3)+var(--safe-left,0px))]">
            <TopRoom extra="var(--safe-top, 0px)">{form}</TopRoom>
          </div>
        </div>
      )}
    </div>
  );
}

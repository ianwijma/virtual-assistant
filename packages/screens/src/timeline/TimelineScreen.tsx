import { ClockCounterClockwise } from "@heem/assets/icons";
import { Card, Icon, IconBox, PageHead, Timeline, TopBar } from "@heem/ui";
import { NarrowPage, topBarOffset } from "../layout/NarrowPage";
import type { WidthClass } from "../layout/width";
import { ApprovalOutcome } from "../overview/ApprovalOutcome";
import { useQuiet } from "../quiet/QuietProvider";
import { buildTimelineRows, type TimelineEntry } from "./entries";

export type TimelineScreenProps = {
  entries: TimelineEntry[];
  widthClass: WidthClass;
  /** The time now, in milliseconds. */
  now: number;
};

/**
 * The Timeline: what is coming above Now, what happened below it, opened at
 * Now. Narrow it is glass cards; from 600 plain cards under a page head, in
 * one column at most 640 wide.
 */
export function TimelineScreen({
  entries,
  widthClass,
  now,
}: TimelineScreenProps) {
  const plain = widthClass !== "narrow";
  const { waitingCount } = useQuiet();
  const rows = buildTimelineRows(entries, now, (entry) => (
    <Card
      plain={plain}
      waiting={entry.waiting}
      leading={<Icon icon={entry.icon} />}
      title={entry.title}
      description={entry.text}
      end={
        entry.approvalOutcome ? (
          <ApprovalOutcome outcome={entry.approvalOutcome} />
        ) : undefined
      }
    />
  ));
  if (!plain) {
    return (
      <NarrowPage bar={<TopBar title="Timeline" waitingCount={waitingCount} />}>
        <Timeline rows={rows} nowOffsetTop={topBarOffset} />
      </NarrowPage>
    );
  }
  return (
    <div className="p-4">
      <PageHead
        leading={
          <IconBox large>
            <Icon icon={ClockCounterClockwise} />
          </IconBox>
        }
        title="Timeline"
        waitingCount={waitingCount}
      />
      <div className="w-full max-w-[640px]">
        <Timeline rows={rows} />
      </div>
    </div>
  );
}

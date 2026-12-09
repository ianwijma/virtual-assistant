import { ClockCounterClockwise } from "@heem/assets/icons";
import { Card, Icon, IconBox, PageHead, Timeline, TopBar } from "@heem/ui";
import type { WidthClass } from "../layout/width";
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
  const rows = buildTimelineRows(entries, now, (entry) => (
    <Card
      plain={plain}
      waiting={entry.waiting}
      leading={<Icon icon={entry.icon} />}
      title={entry.title}
      description={entry.text}
    />
  ));
  return (
    <div className={plain ? "p-4" : "p-3"}>
      {plain ? (
        <PageHead
          leading={
            <IconBox large>
              <Icon icon={ClockCounterClockwise} />
            </IconBox>
          }
          title="Timeline"
        />
      ) : (
        <TopBar title="Timeline" className="mb-3" />
      )}
      <div className={plain ? "w-full max-w-[640px]" : undefined}>
        <Timeline rows={rows} />
      </div>
    </div>
  );
}

import type { ClipboardHistoryLimit } from "@heem/bridge";
import { Banner, Row, Select, SettingsGroup, SettingsLine } from "@heem/ui";
import { useRef, useState } from "react";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type { ClipboardHistory, FeaturesInterface } from "./features";
import { PartialSaveError, useDraft } from "./useDraft";

const HISTORY_OPTIONS = [
  { value: "forever", label: "Forever" },
  { value: "one_year", label: "One year" },
  { value: "one_month", label: "One month" },
];

/** How much each limit keeps: a lower number removes more. */
const KEPT_DAYS: Record<ClipboardHistoryLimit, number> = {
  forever: Number.POSITIVE_INFINITY,
  one_year: 365,
  one_month: 30,
};

/** The size of the kept text, such as "18.2 MB". */
export function textSize(byteCount: number): string {
  if (byteCount < 999_500) return `${Math.ceil(byteCount / 1_000)} kB`;
  return `${(byteCount / 1_000_000).toFixed(1)} MB`;
}

/** One number of what is kept now. */
function Count({ title, value }: { title: string; value: string }) {
  return (
    <Row
      title={title}
      end={<span className="type-body text-text-2">{value}</span>}
    />
  );
}

/** How long the clipboard history is kept, and how much is kept now. */
export function ClipboardView({
  draft,
  onChange,
  savedLimit,
}: ViewProps<ClipboardHistory> & {
  /** What the server holds: a shorter choice than this removes history. */
  savedLimit: ClipboardHistoryLimit;
}) {
  const { historyLimit } = draft;
  const shorter = KEPT_DAYS[historyLimit] < KEPT_DAYS[savedLimit];
  return (
    <>
      <SettingsGroup heading="History">
        <SettingsLine>
          <Select
            label="Keep history"
            changed={historyLimit !== savedLimit}
            options={HISTORY_OPTIONS}
            value={historyLimit}
            onValueChange={(value) =>
              onChange({
                ...draft,
                historyLimit: value as ClipboardHistoryLimit,
              })
            }
          />
          {shorter ? (
            <Banner kind="warning">
              {`Saving removes everything older than one ${historyLimit === "one_month" ? "month" : "year"}, from everyone’s history. Pinned items stay. This cannot be undone.`}
            </Banner>
          ) : null}
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup heading="Kept now, for everyone together">
        <Count
          title="Items"
          value={draft.keptItemCount.toLocaleString("en-US")}
        />
        <Count title="Text" value={textSize(draft.keptTextBytes)} />
      </SettingsGroup>
    </>
  );
}

export function ClipboardPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  // The counts are what the server last gave. They are not part of the draft,
  // so they never count as an unsaved change.
  const [kept, setKept] = useState({ keptItemCount: 0, keptTextBytes: 0 });
  // The saved limit the page shows: the warning was judged against it.
  const shownLimit = useRef<ClipboardHistoryLimit>(undefined);
  const limitOf = ({ historyLimit, ...counts }: ClipboardHistory) => {
    setKept(counts);
    shownLimit.current = historyLimit;
    return { historyLimit };
  };
  const state = useDraft(
    async () => limitOf(await features.loadClipboard()),
    async (limit) => {
      // Another admin may have chosen a longer time since the page was read.
      // Then this save removes history without a warning: show it first.
      const now = await features.loadClipboard();
      if (
        now.historyLimit !== shownLimit.current &&
        KEPT_DAYS[limit.historyLimit] < KEPT_DAYS[now.historyLimit]
      ) {
        throw new PartialSaveError(
          "Someone else changed this. Read the warning, then save again.",
          limitOf(now),
        );
      }
      return limitOf(await features.saveClipboard({ ...limit, ...kept }));
    },
    "",
    "features/clipboard",
  );
  return (
    <FeaturePage
      path={["Clipboard"]}
      title="Clipboard"
      sentence="How long everyone’s clipboard history is kept. No one’s history is shown here."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <ClipboardView
          draft={{ ...draft, ...kept }}
          savedLimit={state.saved?.historyLimit ?? draft.historyLimit}
          onChange={({ historyLimit }) => onChange({ historyLimit })}
        />
      )}
    </FeaturePage>
  );
}

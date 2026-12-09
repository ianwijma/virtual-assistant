import { Banner, PageHead, SaveBar } from "@heem/ui";
import type { ReactNode } from "react";
import type { DraftState } from "./useDraft";

/** The props of the pure view each page exports: the draft and a way to change it. */
export type ViewProps<T> = {
  draft: T;
  onChange: (next: T) => void;
};

/**
 * The shell every features page uses: the head, the page's content once the
 * draft is loaded, a banner when something went wrong, and at the foot the
 * save bar while there are changes.
 */
export function FeaturePage<T extends object>({
  path,
  title,
  sentence,
  state,
  children,
}: {
  path: string[];
  title: string;
  sentence?: string;
  state: DraftState<T>;
  /** The content, given the draft. Use the page's `XxxView` here. */
  children: (draft: T, onChange: (next: T) => void) => ReactNode;
}) {
  const { draft, setDraft, changeCount, saving, problem, save, discard } =
    state;
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-4">
      <PageHead path={path} title={title} sentence={sentence} />
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      {draft === undefined ? (
        problem ? null : (
          <p className="type-body text-text-2">Loading</p>
        )
      ) : (
        children(draft, setDraft)
      )}
      <SaveBar
        className="sticky bottom-3"
        changeCount={changeCount}
        saving={saving}
        onDiscard={discard}
        onSave={save}
      />
    </div>
  );
}

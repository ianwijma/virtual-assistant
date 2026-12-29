import { Banner, LeaveSheetLayer, PageHead } from "@heem/ui";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { PageSaveBar } from "../../frame/PageSaveBar";
import type { OpenItemProps } from "../../useOpenItem";
import type { DraftState } from "./useDraft";

/** The props of the pure view each page exports: the draft and a way to change it. */
export type ViewProps<T> = {
  draft: T;
  onChange: (next: T) => void;
};

/** How a frame saves or drops the draft it was told about. */
export type DraftActions = Pick<
  DraftState<object>,
  "saveToLeave" | "saveSettled" | "discard"
>;

/** The props every features page takes. */
export type PageProps<Features> = OpenItemProps & {
  features: Features;
  /** Called when the number of unsaved changes changes, so a frame can ask before it switches destination. */
  onUnsavedChanges?: (changeCount: number, actions: DraftActions) => void;
  /**
   * A page that shows a second level puts its way back here. The frame takes it
   * on a phone's Back, and when the page's own destination is pressed again.
   */
  innerBack?: { current: (() => void) | null };
  /**
   * The frame's leave sheet, for a choice inside the page that drops the draft:
   * give it to `useLeaveGuard`. `changes` says what changed.
   */
  askToLeave?: (go: () => void, changes: readonly string[]) => void;
  /** Opens the frame's AI providers page, without asking: ask first. */
  onOpenAiProviders?: () => void;
};

/**
 * The guard for a choice inside a page that would drop the draft (another
 * person's page, for example). `request(go)` runs `go` at once when nothing is
 * unsaved. Otherwise it holds `go` and shows the leave sheet in `sheet`: Save
 * saves and then goes, Discard discards and then goes, Stay keeps the draft.
 * In a frame the frame asks (`askToLeave`), so there is never a second sheet.
 */
export function useLeaveGuard<T extends object>(
  state: DraftState<T>,
  /** What changed, in words, for the sheet. */
  changes: readonly string[],
  askToLeave?: PageProps<unknown>["askToLeave"],
) {
  const [held, setHeld] = useState<{ go: () => void }>();
  const { changeCount, save, discard } = state;
  const request = (go: () => void) => {
    if (askToLeave) askToLeave(go, changes);
    else if (changeCount === 0) go();
    else setHeld({ go });
  };
  const sheet =
    held === undefined ? null : (
      <LeaveSheetLayer
        changes={changes}
        onSave={() => {
          const { go } = held;
          void save().then((saved) => {
            if (saved) {
              setHeld(undefined);
              go();
            } else {
              // The save failed: the banner says why, and the admin stays.
              setHeld(undefined);
            }
          });
        }}
        onDiscard={() => {
          const { go } = held;
          discard();
          setHeld(undefined);
          go();
        }}
        onStay={() => setHeld(undefined)}
      />
    );
  return { request, sheet };
}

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
  onUnsavedChanges,
  hasOwnSave,
  children,
}: {
  /** The content has a button that saves: there is no save bar. */
  hasOwnSave?: boolean;
  path: string[];
  title: string;
  sentence?: string;
  state: DraftState<T>;
  onUnsavedChanges?: PageProps<unknown>["onUnsavedChanges"];
  /** The content, given the draft. Use the page's `XxxView` here. */
  children: (draft: T, onChange: (next: T) => void) => ReactNode;
}) {
  const { draft, setDraft, changeCount, saving, problem, save, discard } =
    state;
  const report = useRef(onUnsavedChanges);
  report.current = onUnsavedChanges;
  const { saveToLeave, saveSettled } = state;
  const actions = useRef({ saveToLeave, saveSettled, discard });
  actions.current = { saveToLeave, saveSettled, discard };
  useEffect(() => {
    report.current?.(changeCount, actions.current);
  }, [changeCount]);
  // A page that is gone has nothing unsaved.
  useEffect(() => () => report.current?.(0, actions.current), []);
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-4">
      <PageHead path={path} title={title} sentence={sentence} />
      {draft === undefined ? (
        problem ? (
          <Banner kind="error">{problem}</Banner>
        ) : (
          <p className="type-body text-text-2">Loading</p>
        )
      ) : (
        children(draft, setDraft)
      )}
      <PageSaveBar
        problem={draft === undefined ? "" : problem}
        changeCount={changeCount}
        saving={saving}
        isHidden={hasOwnSave}
        onDiscard={discard}
        onSave={() => void save()}
      />
    </div>
  );
}

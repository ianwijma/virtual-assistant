import { Button } from "../../../core/button/Button";
import { Sheet, SheetLayer } from "../sheet/Sheet";
import { leaveSentence } from "./leaveSentence";

export type LeaveSheetProps = {
  /** The names of what changed, such as ["Wake word", "Night dimming"]. */
  changes: readonly string[];
  /** The word on the first button, when it does something else than save, such as "Start". */
  saveLabel?: string;
  /** False for what can only stay or go, such as words in a chat bar. */
  canSave?: boolean;
  onSave?: () => void;
  onDiscard?: () => void;
  /** Stay is its way out: there is no X. */
  onStay?: () => void;
  className?: string;
};

/**
 * The small question when a page with unsaved changes is left. Save is the
 * one primary action, Discard a plain button, Stay is quiet.
 */
export function LeaveSheet({
  changes,
  saveLabel = "Save",
  canSave = true,
  onSave,
  onDiscard,
  onStay,
  className,
}: LeaveSheetProps) {
  return (
    <Sheet kind="leave" label="Save your changes?" className={className}>
      <div className="flex flex-col gap-1">
        <span className="type-heading">Save your changes?</span>
        <span className="type-label text-text-2">{leaveSentence(changes)}</span>
      </div>
      <div className="flex flex-col gap-2">
        {canSave ? (
          <Button kind="primary" block onClick={onSave}>
            {saveLabel}
          </Button>
        ) : null}
        <Button block onClick={onDiscard}>
          Discard
        </Button>
        <Button kind="quiet" block onClick={onStay}>
          Stay
        </Button>
      </div>
    </Sheet>
  );
}

/**
 * The leave sheet over a dimmed screen. A touch outside it and Esc mean
 * Stay, and so does a swipe down. It fills its positioned parent. With
 * `open` false it stays until its closing motion has ended; `still` only
 * draws it, for examples that stay open.
 */
export function LeaveSheetLayer({
  className,
  open,
  still,
  origin,
  ...props
}: LeaveSheetProps & {
  className?: string;
  open?: boolean;
  still?: boolean;
  origin?: HTMLElement | null;
}) {
  return (
    <SheetLayer
      open={open}
      still={still}
      origin={origin}
      onDismiss={props.onStay}
      className={className}
    >
      <LeaveSheet {...props} />
    </SheetLayer>
  );
}

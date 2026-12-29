import { Banner, SaveBar, type SaveBarProps } from "@heem/ui";
import { createContext, type ReactNode, useContext, useState } from "react";
import { createPortal } from "react-dom";
import { useUnsavedForm } from "./unsavedForm";

/**
 * The place for the save bar of the open page. `null` until it is drawn,
 * `undefined` for a page that is not in the frame.
 */
const SaveSlot = createContext<HTMLElement | null | undefined>(undefined);

/**
 * The page column of the frame: it scrolls, and the save bar floats at its foot,
 * 12 px from the edges, wherever the page is scrolled to. The bar's place is the
 * last part of the page, so the last row scrolls clear of it, whatever its
 * height, and without a bar it takes no extra room.
 */
export function PageScroll({ children }: { children: ReactNode }) {
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  return (
    // The scroll padding keeps a focused field clear of the bar. The page has no
    // padding at its foot: browsers differ in whether a sticky part counts it.
    // The bar's place has it instead: 12 px under the bar, and together with
    // the gap 24 px while there is none. No part shrinks: a list would clip its
    // rows instead of making the page scroll.
    <main className="[&>*]:shrink-0 relative flex min-h-[0] flex-1 scroll-pb-[calc(var(--s-16)+var(--s-6))] flex-col gap-4 overflow-y-auto px-6 pt-6">
      <SaveSlot value={slot}>{children}</SaveSlot>
      <div
        ref={setSlot}
        className="sticky bottom-[0px] z-[4] mx-[calc(var(--s-3)*-1)] mt-auto flex-none pb-3 empty:pb-2"
      />
    </main>
  );
}

/**
 * The save bar of a page. A page draws it anywhere in its content, and it shows
 * at the foot of the screen.
 */
export function PageSaveBar({
  problem,
  isHidden = false,
  ...bar
}: SaveBarProps & {
  /** The page has a button of its own that saves. What went wrong still shows. */
  isHidden?: boolean;
  /** Why the last save failed, shown right above the bar. */
  problem?: string;
}) {
  const slot = useContext(SaveSlot);
  useUnsavedForm(
    bar.changeCount > 0
      ? {
          isSaving: bar.saving ?? false,
          save: () => {
            bar.onSave?.();
            return undefined;
          },
        }
      : undefined,
  );
  const shown = (
    <>
      {problem ? (
        <Banner
          kind="error"
          className={bar.changeCount > 0 && !isHidden ? "mb-2" : ""}
        >
          {problem}
        </Banner>
      ) : null}
      {isHidden ? null : <SaveBar {...bar} />}
    </>
  );
  if (slot === undefined) {
    return <div className="sticky bottom-3 z-[4]">{shown}</div>;
  }
  return slot ? createPortal(shown, slot) : null;
}

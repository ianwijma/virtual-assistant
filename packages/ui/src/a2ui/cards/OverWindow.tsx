import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { SheetLayer } from "../../composed/frames/sheet/Sheet";

/**
 * A sheet of a card, over the whole window. The thread around the card scrolls
 * and would cut it off, so it is drawn in `host`: see `themeHost`.
 */
export function OverWindow({
  host,
  open,
  onDismiss,
  children,
}: {
  host: HTMLElement;
  open: boolean;
  onDismiss: () => void;
  children: ReactNode;
}) {
  return createPortal(
    <div className="pointer-events-none fixed inset-[0px] z-50">
      <SheetLayer
        open={open}
        onDismiss={onDismiss}
        className="pointer-events-auto"
      >
        {children}
      </SheetLayer>
    </div>,
    host,
  );
}

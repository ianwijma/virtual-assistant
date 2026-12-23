import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { themeHost } from "../../core/shared/theme-host";

/**
 * A place over the whole window for the sheets a card opens, with the look of
 * the card. `from` is an element of the card.
 */
export function OverWindow({
  from,
  children,
}: {
  from: HTMLElement | null;
  children: ReactNode;
}) {
  if (!from) return null;
  return createPortal(
    <div className="pointer-events-none fixed inset-[0px] z-50 [&>*]:pointer-events-auto">
      {children}
    </div>,
    themeHost(from),
  );
}

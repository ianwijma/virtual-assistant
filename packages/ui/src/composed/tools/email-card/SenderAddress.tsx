import { useEffect, useRef } from "react";
import { cx } from "../../../core/shared/hooks";

// Characters that turn the direction of text, take no room or look like none.
// An address has no use for them, so each shows as its number.
const hidden = /[\p{Cc}\p{Cf}\p{Z}\p{Default_Ignorable_Code_Point}\u{2800}]/gu;

function plain(address: string): string {
  return address.replace(
    hidden,
    (found) =>
      `[U+${(found.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}]`,
  );
}

/**
 * The sender's address, whole and on one line. It is never cut: a long one
 * scrolls sideways, by touch, wheel and arrow keys.
 */
export function SenderAddress({
  address,
  className,
}: {
  address: string;
  className?: string;
}) {
  const line = useRef<HTMLElement>(null);
  // A wheel turns up and down: here it moves along the line. Not React's
  // `onWheel`, which cannot stop the page from scrolling too.
  useEffect(() => {
    const element = line.current;
    if (!element) return;
    const turn = (event: WheelEvent) => {
      if (element.scrollWidth <= element.clientWidth) return;
      event.preventDefault();
      element.scrollLeft += event.deltaX + event.deltaY;
    };
    element.addEventListener("wheel", turn, { passive: false });
    return () => element.removeEventListener("wheel", turn);
  }, []);
  return (
    <section
      ref={line}
      aria-label="Sender's address"
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it
      tabIndex={0}
      dir="ltr"
      className={cx(
        "min-w-[0] overflow-x-auto whitespace-nowrap rounded-xs [scrollbar-width:thin] [unicode-bidi:bidi-override]",
        "outline-solid outline-transparent outline-focus focus-visible:outline-accent",
        className,
      )}
    >
      {plain(address)}
    </section>
  );
}

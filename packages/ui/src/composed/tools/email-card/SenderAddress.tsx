import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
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

// The edge fades where the line goes on, as the lists and menus fade theirs.
const fades = {
  left: "[mask-image:linear-gradient(to_right,transparent,#000_var(--s-5))]",
  right: "[mask-image:linear-gradient(to_left,transparent,#000_var(--s-5))]",
  both: "[mask-image:linear-gradient(to_right,transparent,#000_var(--s-5),#000_calc(100%-var(--s-5)),transparent)]",
};

/**
 * The sender's address, whole and on one line. It is never cut: a long one
 * scrolls sideways, by touch, wheel and arrow keys. It starts at its end, as
 * the domain that counts stands there.
 */
export function SenderAddress({
  address,
  label,
  className,
}: {
  address: string;
  /** Whose address it is, such as "To", read out before it. Without it the sender's. */
  label?: string;
  className?: string;
}) {
  const line = useRef<HTMLElement>(null);
  const [fade, setFade] = useState<keyof typeof fades>();
  // Until the person scrolls away from the end, the line stays there.
  const atEnd = useRef(true);
  const measure = useCallback(() => {
    const element = line.current;
    if (!element) return;
    const left = element.scrollLeft > 1;
    const right =
      element.scrollLeft + element.clientWidth < element.scrollWidth - 1;
    setFade(left ? (right ? "both" : "left") : right ? "right" : undefined);
  }, []);
  const shown = plain(address);
  // Another address, or another width, shows the end again.
  useLayoutEffect(() => {
    const element = line.current;
    if (!element || shown === "") return;
    atEnd.current = true;
    const settle = () => {
      if (atEnd.current) element.scrollLeft = element.scrollWidth;
      measure();
    };
    settle();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(settle);
    observer.observe(element);
    return () => observer.disconnect();
  }, [shown, measure]);
  const onScroll = () => {
    const element = line.current;
    if (!element) return;
    atEnd.current =
      element.scrollLeft + element.clientWidth >= element.scrollWidth - 1;
    measure();
  };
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
    // The ring is drawn around the line, as the fade would take it with it.
    <span className="flex min-w-[0] flex-col rounded-xs outline-solid outline-transparent outline-focus has-focus-visible:outline-accent">
      <section
        ref={line}
        aria-label={label ? `${label} ${shown}` : "Sender's address"}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it
        tabIndex={0}
        dir="ltr"
        onScroll={onScroll}
        className={cx(
          "min-w-[0] overflow-x-auto whitespace-nowrap outline-none [scrollbar-width:thin] [unicode-bidi:bidi-override]",
          fade && fades[fade],
          className,
        )}
      >
        {shown}
      </section>
    </span>
  );
}

import { X } from "@heem/assets/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { Glass, Scrim } from "../../../core/surface/Surface";

/** The widest a sheet gets: a card 384, a form 448, the leave sheet 320. */
export type SheetKind = "card" | "form" | "leave";

export type SheetProps = {
  kind?: SheetKind;
  /** Rises from the bottom, full width, with a grab handle and an X. */
  lower?: boolean;
  title?: ReactNode;
  /** Shows the X (32 roomy, 24 compact, 8 from the corner) when given. */
  onClose?: () => void;
  closeLabel?: string;
  /** The button row at the foot. */
  actions?: ReactNode;
  /** The content scrolls inside; the title and the X stay. */
  scrolls?: boolean;
  className?: string;
  children?: ReactNode;
};

// The widest a sheet gets, in steps of s-16.
const widths: Record<SheetKind, string> = {
  card: "max-w-[calc(var(--s-16)*6)]",
  form: "max-w-[calc(var(--s-16)*7)]",
  leave: "max-w-[calc(var(--s-16)*5)]",
};

// Where blur is not possible a sheet is solid: rows under flat glass would show through.
const solidWithoutBlur =
  "supports-[not(backdrop-filter:blur(1px))]:bg-glass-solid!";

const fade =
  "[mask-image:linear-gradient(to_bottom,#000_calc(100%-var(--control-h)*.6),transparent)]";

// The content that scrolls: a faint fade at the cut-off, gone at the end.
function Scrolling({ children }: { children?: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [atEnd, setAtEnd] = useState(false);
  const measure = () => {
    const element = box.current;
    if (!element) return;
    setAtEnd(
      element.scrollTop + element.clientHeight >= element.scrollHeight - 1,
    );
  };
  useEffect(measure, [children]);
  return (
    <div
      ref={box}
      onScroll={measure}
      className={cx(
        "min-h-[0] overflow-y-auto overscroll-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
        !atEnd && fade,
      )}
    >
      {children}
    </div>
  );
}

/** Thick glass over the rest of the screen, in the middle or from the bottom. */
export function Sheet({
  kind = "card",
  lower,
  title,
  onClose,
  closeLabel = "Close",
  actions,
  scrolls,
  className,
  children,
}: SheetProps) {
  const leave = kind === "leave";
  return (
    <Glass
      thick
      role="dialog"
      aria-modal="true"
      className={cx(
        "relative flex w-full flex-col p-4",
        solidWithoutBlur,
        kind === "form" || leave ? "gap-4" : "gap-3",
        lower
          ? "max-h-[85%] rounded-b-none border-b-0 pb-6"
          : cx("max-h-full", widths[kind]),
        className,
      )}
    >
      {lower ? (
        <span
          aria-hidden="true"
          className="-mt-1 h-1 w-8 flex-none self-center rounded-full bg-text-3"
        />
      ) : null}
      {onClose ? (
        <Button
          kind="quiet"
          size="small"
          iconOnly
          aria-label={closeLabel}
          onClick={onClose}
          className="absolute! top-2 right-2 z-[1]"
        >
          <Icon icon={X} small />
        </Button>
      ) : null}
      {title ? (
        <div
          className={cx(
            "flex min-w-[0] flex-none items-center gap-2 [&>svg]:text-text-2",
            onClose && "pr-[calc(var(--control-h-sm)+var(--s-2))]",
            kind === "form" ? "type-heading" : "type-body-strong",
          )}
        >
          {title}
        </div>
      ) : null}
      {scrolls ? <Scrolling>{children}</Scrolling> : children}
      {actions ? (
        <div className="flex flex-none gap-2 [&>*]:min-w-[0] [&>*]:flex-1">
          {actions}
        </div>
      ) : null}
    </Glass>
  );
}

/**
 * Fills its positioned parent: the dimmed layer (the page colour at 55%, a
 * slight blur) and the sheet, in the middle or, when lower, flush at the
 * bottom. A touch on the dimmed area and Esc call `onDismiss`.
 */
export function SheetLayer({
  onDismiss,
  lower,
  className,
  children,
}: {
  onDismiss?: () => void;
  lower?: boolean;
  className?: string;
  children: ReactNode;
}) {
  const dismiss = useRef(onDismiss);
  dismiss.current = onDismiss;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") dismiss.current?.();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
  return (
    <div
      className={cx(
        "absolute inset-[0px] z-[5] flex justify-center",
        lower ? "items-end p-[0px]" : "items-center p-3",
        className,
      )}
    >
      <Scrim
        aria-hidden="true"
        onClick={onDismiss}
        className="absolute inset-[0px] [backdrop-filter:blur(calc(var(--s-1)*.75))]"
      />
      {children}
    </div>
  );
}

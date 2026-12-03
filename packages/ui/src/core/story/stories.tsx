import {
  type CSSProperties,
  type HTMLAttributes,
  type ReactNode,
  useEffect,
  useRef,
} from "react";
import { cx } from "../shared/hooks";
import { Backdrop, Glass, Surface } from "../surface/Surface";

// Helpers for the stories of the controls. Not part of the library.

// A stand-in for a photo wallpaper. The colours are the pages' own.
const wallpaperGround: CSSProperties = {
  background: [
    "radial-gradient(40% 50% at 20% 30%, #f6c98a 0, transparent 70%)",
    "radial-gradient(45% 55% at 80% 20%, #7fb5d8 0, transparent 70%)",
    "radial-gradient(60% 60% at 60% 95%, #4f7a5a 0, transparent 70%)",
    "#c9b9a4",
  ].join(", "),
};

/** A stand-in for a photo wallpaper, or for the desktop behind the launcher. */
export function Wallpaper({
  className,
  style,
  ...rest
}: HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={className}
      style={{ ...wallpaperGround, ...style }}
      {...rest}
    />
  );
}

/**
 * A specimen with its name under it, as on the pages. The name is the page's
 * caption type. `width` fixes the width of the specimen in pixels.
 */
export function Cell({
  caption,
  width,
  children,
}: {
  caption: string;
  width?: number;
  children: ReactNode;
}) {
  return (
    <figure
      className="m-[0] flex min-w-[0] flex-col items-start gap-[6px]"
      style={width === undefined ? undefined : { width }}
    >
      {children}
      <figcaption className="font-body [font-weight:500] text-[11px] leading-[14px] tracking-[0] text-text-2">
        {caption}
      </figcaption>
    </figure>
  );
}

/** A specimen with its name above it, as the pages of the lists and chats do. */
export function CellAbove({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <div className="flex min-w-[0] flex-col gap-1">
      <span className="font-body [font-weight:500] text-[11px] leading-[14px] tracking-[0] text-text-2">
        {caption}
      </span>
      {children}
    </div>
  );
}

/**
 * A wrapping row of cells. They sit on their bottom line by default, or at
 * their tops with `align="top"`. With `centred` the specimen and its name
 * are centred in each cell.
 */
export function Cells({
  align = "bottom",
  centred = false,
  children,
}: {
  align?: "bottom" | "top";
  centred?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      className={cx(
        "flex flex-wrap gap-x-[16px] gap-y-[14px]",
        align === "top" ? "items-start" : "items-end",
        centred && "[&>figure]:items-center",
      )}
    >
      {children}
    </div>
  );
}

/**
 * The specimen over the soft backdrop, with no surface of its own. With
 * `align` the children are laid out as `Cells` of that alignment.
 */
export function OnBackdrop({
  align,
  children,
}: {
  align?: "bottom" | "top";
  children: ReactNode;
}) {
  return (
    <Backdrop className="rounded-xl p-6">
      {align ? <Cells align={align}>{children}</Cells> : children}
    </Backdrop>
  );
}

/** The specimen on glass, over the backdrop. */
export function OnGlass({ children }: { children: ReactNode }) {
  return (
    <OnBackdrop>
      <Glass className="p-4">{children}</Glass>
    </OnBackdrop>
  );
}

/** The specimen on a plain surface, over the backdrop. */
export function OnPlain({ children }: { children: ReactNode }) {
  return (
    <OnBackdrop>
      <Surface className="p-4">{children}</Surface>
    </OnBackdrop>
  );
}

/** Both grounds, one under the other. */
export function OnBoth({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col gap-4">
      <OnGlass>{children}</OnGlass>
      <OnPlain>{children}</OnPlain>
    </div>
  );
}

/** Puts the keyboard focus on the first control inside, so a story can show focus. */
export function FocusOnMount({ children }: { children: ReactNode }) {
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    box.current
      ?.querySelector<HTMLElement>(
        "button:not(:disabled), input:not(:disabled), [tabindex='0']",
      )
      ?.focus();
  }, []);
  return (
    <span ref={box} className="contents">
      {children}
    </span>
  );
}

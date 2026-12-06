import type { CSSProperties, ReactNode } from "react";
import { cx } from "../../../core/shared/hooks";
import { Backdrop } from "../../../core/surface/Surface";

/**
 * A small screen for the stories, as the `.vp` frames of the approved
 * pages: the backdrop, a hairline and a large corner. Give it the size
 * the page draws, such as `width={300} height={460}`.
 */
export function Viewport({
  width,
  height,
  className,
  style,
  children,
}: {
  width?: number | string;
  height?: number | string;
  className?: string;
  style?: CSSProperties;
  children?: ReactNode;
}) {
  return (
    <Backdrop
      className={cx(
        "relative max-w-full flex-none overflow-hidden rounded-lg border border-solid border-line",
        className,
      )}
      style={{ width, height, ...style }}
    >
      {children}
    </Backdrop>
  );
}

/**
 * The ground of a demo on the approved pages (`.demo`, "Light · on the
 * backdrop"): the backdrop with a 20 corner and 20 padding (16 on top).
 * Pass `bare` for a section the page draws with `data-ground="bare"`.
 */
export function Stage({
  bare,
  className,
  children,
}: {
  bare?: boolean;
  className?: string;
  children: ReactNode;
}) {
  if (bare) {
    return <div className={className}>{children}</div>;
  }
  return (
    <Backdrop
      className={cx("rounded-[20px] px-[20px] pt-4 pb-[20px]", className)}
    >
      {children}
    </Backdrop>
  );
}

/**
 * A captioned viewport, as `.stack` with `.cap-under` on the approved
 * pages: the caption (500 11/14, text-2) sits above, 10 apart.
 */
export function Captioned({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <div className="flex min-w-[0px] flex-col gap-[10px]">
      <span className="text-[11px] leading-[14px] [font-weight:500] text-text-2">
        {caption}
      </span>
      {children}
    </div>
  );
}

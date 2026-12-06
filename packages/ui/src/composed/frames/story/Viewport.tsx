import type { CSSProperties, ReactNode } from "react";
import { cx } from "../../../core/shared/hooks";
import { Backdrop, Glass, Surface } from "../../../core/surface/Surface";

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

export type StageGround = "glass" | "thick" | "plain" | "bare";

const stageInner = "flex min-w-[0px] flex-col gap-[16px] [&>*]:min-w-[0px]";

/**
 * The stage of a demo on the approved pages, as `lib/page.js` builds it
 * from `<div class="demo" data-ground=...>`: the backdrop with a hairline,
 * a 20 corner, padding 16 20 20 and a 10 gap; inside it the ground the
 * page names (glass by default, thick glass, a plain surface, or bare on
 * the backdrop) with padding `pad`. Pass the section's `data-ground`.
 * The "LIGHT · ON ..." caption of the page is page chrome and left out.
 */
export function Stage({
  ground = "glass",
  className,
  children,
}: {
  ground?: StageGround;
  className?: string;
  children: ReactNode;
}) {
  const inner =
    ground === "bare" ? (
      <div className={stageInner}>{children}</div>
    ) : ground === "plain" ? (
      <Surface className={cx(stageInner, "p-pad")}>{children}</Surface>
    ) : (
      <Glass thick={ground === "thick"} className={cx(stageInner, "p-pad")}>
        {children}
      </Glass>
    );
  return (
    <Backdrop
      className={cx(
        "flex min-w-[0px] flex-col gap-[10px] overflow-hidden rounded-[20px] border border-solid border-line px-[20px] pt-4 pb-[20px]",
        className,
      )}
    >
      {inner}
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

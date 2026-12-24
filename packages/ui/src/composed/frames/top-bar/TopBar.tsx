import { CloudSlash } from "@heem/assets/icons";
import {
  type CSSProperties,
  type HTMLAttributes,
  type ReactNode,
  useLayoutEffect,
  useRef,
} from "react";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { BackLink } from "../../../core/link/Link";
import { cx } from "../../../core/shared/hooks";
import { Glass, type GlassProps } from "../../../core/surface/Surface";
import { waitingWords } from "../page-head/PageHead";

export type TopBarProps = Omit<HTMLAttributes<HTMLDivElement>, "title"> & {
  /** The title of the area, or of the page that is open. */
  title: string;
  /**
   * The name of the level above. Given, the bar is drilled in: back link,
   * title in the middle, then the end. Without it the bar is at the root of
   * an area: title, then the person's avatar.
   */
  backLabel?: string;
  onBack?: () => void;
  /** Root only: the person's avatar, a core `Avatar` of size 32. */
  avatar?: ReactNode;
  avatarLabel?: string;
  onAvatar?: () => void;
  /** Drilled in only: one small quiet button, such as "Edit". */
  action?: ReactNode;
  /**
   * The count of changes waiting to be sent, while home cannot be reached.
   * At the root the chip says "2 waiting"; drilled in it is the icon and the
   * number, and it takes the end from the action.
   */
  waitingCount?: number;
  /** Where glass cannot be blurred. */
  fallback?: GlassProps["fallback"];
};

/** The chip of the changes waiting: sentence case, so it stays short. */
export function WaitingCount({
  children,
  className,
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <Chip
      kind="accent"
      className={cx(
        "flex-none type-label! [font-weight:600]! tracking-[0]! normal-case!",
        className,
      )}
    >
      <Icon icon={CloudSlash} small />
      {children}
    </Chip>
  );
}

const avatarButton =
  "relative inline-flex flex-none cursor-pointer rounded-full border-0 bg-transparent p-[0px] " +
  // The touch area reaches the edge of the bar around the avatar.
  "after:absolute after:-inset-2 after:content-[''] " +
  "transition-[opacity,background-color] duration-fast ease-standard " +
  "hover:bg-control-hover active:opacity-70 " +
  "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent";

/**
 * CSS cannot tell that a text is cut, so it is measured: in the middle first,
 * and marked on the bar when it is cut there and gets more room moved.
 */
function placeTitle(words: HTMLElement) {
  const bar = words.parentElement;
  if (!bar) return;
  delete bar.dataset.titleMoved;
  const middle = words.clientWidth;
  if (words.scrollWidth <= middle) return;
  bar.dataset.titleMoved = "";
  // A long back label and a wide control can leave less than the middle.
  if (words.clientWidth <= middle) delete bar.dataset.titleMoved;
}

/**
 * The floating glass pill at the top of a narrow screen. The title is
 * centred on the bar when drilled in. One that does not fit there takes the
 * room after the back link instead, and is cut with dots only when that is
 * too small (decision 2147).
 */
export function TopBar({
  title,
  backLabel,
  onBack,
  avatar,
  avatarLabel = "Your page",
  onAvatar,
  action,
  waitingCount,
  fallback,
  className,
  ...rest
}: TopBarProps) {
  const drilled = backLabel !== undefined;
  // The chip is for changes waiting to send: none waiting, no chip.
  const waiting = waitingCount !== undefined && waitingCount > 0;
  const titleRef = useRef<HTMLSpanElement>(null);
  const endRef = useRef<HTMLSpanElement>(null);
  // A new title or back label decides again where the title goes.
  useLayoutEffect(() => {
    if (drilled && titleRef.current) placeTitle(titleRef.current);
  }, [drilled, title, backLabel]);
  // So does a new size of the bar or of the control at the end, or a font
  // that arrives. Moving the title changes neither size, so it cannot loop.
  useLayoutEffect(() => {
    const words = titleRef.current;
    const end = endRef.current;
    if (!drilled || !words?.parentElement || !end) return;
    let mounted = true;
    const place = () => {
      if (mounted) placeTitle(words);
    };
    const fonts = document.fonts;
    void fonts?.ready.then(place);
    fonts?.addEventListener("loadingdone", place);
    const observer =
      typeof ResizeObserver === "undefined"
        ? undefined
        : new ResizeObserver(place);
    observer?.observe(words.parentElement);
    observer?.observe(end);
    return () => {
      mounted = false;
      fonts?.removeEventListener("loadingdone", place);
      observer?.disconnect();
    };
  }, [drilled]);
  return (
    <Glass
      fallback={fallback}
      data-top-bar=""
      className={cx(
        // A pill; the title may take 40% of the bar, so both ends keep room.
        "flex min-h-[calc(var(--control-h-sm)+var(--s-4)+2px)] items-center gap-2 rounded-full! py-2 [--top-title-w:40cqw] [container-type:inline-size]",
        drilled ? "px-3" : "ps-4 pe-2",
        className,
      )}
      {...rest}
    >
      {drilled ? (
        <>
          <span className="relative flex min-w-[0] flex-[1_1_0] items-center self-stretch in-data-title-moved:max-w-1/2 in-data-title-moved:flex-none">
            <BackLink
              onClick={onBack}
              data-top-back=""
              // The link's touch area is the whole start of the bar, not only its words.
              // Moved, the start is only as wide as the link, less its
              // negative margin: the link takes that back, or it is cut.
              className="-ms-1 h-(--control-h-sm) max-w-full min-w-[0] ps-1 pe-2 in-data-title-moved:max-w-[calc(100%+var(--s-1))] [&_svg]:shrink-0 after:absolute after:inset-[0px] after:content-['']"
            >
              <span className="min-w-[0] truncate">{backLabel}</span>
            </BackLink>
          </span>
          <span
            ref={titleRef}
            className="type-body-strong max-w-(--top-title-w) min-w-[0] flex-[0_1_auto] truncate text-center text-text in-data-title-moved:max-w-none in-data-title-moved:flex-1"
          >
            {title}
          </span>
          <span className="flex min-w-[0] flex-[1_1_0] items-center justify-end in-data-title-moved:flex-none">
            {/* As wide as the control, moved or not, so it can be watched. */}
            <span ref={endRef} className="flex flex-none">
              {waiting ? <WaitingCount>{waitingCount}</WaitingCount> : action}
            </span>
          </span>
        </>
      ) : (
        <>
          <span className="type-body-strong min-w-[0] flex-1 truncate text-text">
            {title}
          </span>
          {waiting ? <WaitingCount>{waitingCount} waiting</WaitingCount> : null}
          {avatar ? (
            <button
              type="button"
              aria-label={avatarLabel}
              data-top-avatar=""
              onClick={onAvatar}
              className={avatarButton}
            >
              {avatar}
            </button>
          ) : null}
        </>
      )}
    </Glass>
  );
}

/**
 * Where the client floats the bar: over the top of the screen. It holds the
 * bar, then the wait line, then the banner. The bar and the wait line are
 * inset; the banner runs edge to edge.
 */
export function TopDock({
  className,
  ...rest
}: HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={cx(
        "absolute inset-x-[0px] top-[0px] z-[4] flex flex-col gap-2 pt-3",
        "[&>[data-top-bar]]:mx-3",
        "[&>[role=progressbar]]:mx-5 [&>[role=progressbar]]:w-auto",
        className,
      )}
      {...rest}
    />
  );
}

/**
 * The room the scrolling content keeps at its top for the dock: the inset,
 * the bar and the gap under it. `extra` is what a wait line or a banner adds.
 */
export function TopRoom({
  extra = "0px",
  className,
  style,
  ...rest
}: HTMLAttributes<HTMLDivElement> & { extra?: string }) {
  const room: CSSProperties = {
    paddingTop: `calc(var(--s-3) + var(--control-h-sm) + var(--s-4) + 2px + var(--s-2) + ${extra})`,
    ...style,
  };
  return <div className={className} style={room} {...rest} />;
}

/**
 * Medium and wide screens have no bar. The wait line, the banner and the
 * count sit at the top of the page column, the count beside the page title.
 */
export function TopWide({
  title,
  waitingCount,
  waitLine,
  banner,
  className,
}: {
  title: string;
  waitingCount?: number;
  /** The wait line, flush with the top edge of the column. */
  waitLine?: ReactNode;
  /** The banner, under the wait line. */
  banner?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cx("flex min-w-[0] flex-col", className)}>
      {waitLine}
      {banner}
      <div className="flex min-w-[0] items-center gap-3 px-pad pt-4 pb-2">
        <h2 className="type-title m-[0] min-w-[0] truncate">{title}</h2>
        {waitingCount === undefined || waitingCount <= 0 ? null : (
          <WaitingCount className="mt-[2px]">
            {waitingWords(waitingCount)}
          </WaitingCount>
        )}
      </div>
    </div>
  );
}

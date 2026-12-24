import { CloudSlash } from "@heem/assets/icons";
import type { CSSProperties, ReactNode } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";

export type SaveBarProps = {
  /** How many changes are not saved. With none, the bar is not drawn and takes no room. */
  changeCount: number;
  /** Home cannot be reached: a second line says where Save keeps them. */
  offline?: boolean;
  /** Being sent: Save shows waiting and Discard is dimmed. The count stays. */
  saving?: boolean;
  onDiscard?: () => void;
  onSave?: () => void;
  className?: string;
};

/** "1 change", "2 changes". */
function changeWords(changeCount: number) {
  return changeCount === 1 ? "1 change" : `${changeCount} changes`;
}

/** Says how many changes are not saved, with Discard and Save. */
export function SaveBar({
  changeCount,
  offline,
  saving,
  onDiscard,
  onSave,
  className,
}: SaveBarProps) {
  if (changeCount <= 0) return null;
  return (
    <Glass
      // Marks a draft that is not saved: the bar is there only then.
      data-save-bar=""
      className={cx(
        "flex min-h-[calc(var(--control-h-sm)+var(--s-4)+2px)] items-center gap-2 rounded-xl! py-2 pr-2 pl-4",
        className,
      )}
    >
      <span className="flex min-w-[0] flex-1 flex-col justify-center">
        <span className="type-label flex items-center gap-2 whitespace-nowrap [font-weight:600]! text-text">
          <Dot kind="accent" />
          {changeWords(changeCount)}
        </span>
        {offline ? (
          <span className="type-label flex items-center gap-1 pl-4 text-text-2">
            <Icon icon={CloudSlash} small />
            Save keeps them on this device
          </span>
        ) : null}
      </span>
      <Button kind="quiet" size="small" disabled={saving} onClick={onDiscard}>
        Discard
      </Button>
      <Button kind="primary" size="small" waiting={saving} onClick={onSave}>
        Save
      </Button>
    </Glass>
  );
}

/**
 * Where the client floats the bar: inset from the edges of its positioned
 * parent, at the foot. On a narrow screen it sits above the tab bar; give
 * the height of the tab bar plus its own inset as `tabsHeight`.
 */
export function SaveDock({
  aboveTabs,
  tabsHeight,
  className,
  children,
}: {
  aboveTabs?: boolean;
  tabsHeight?: number | string;
  className?: string;
  children?: ReactNode;
}) {
  const style = (
    tabsHeight === undefined
      ? undefined
      : {
          "--save-tabs":
            typeof tabsHeight === "number" ? `${tabsHeight}px` : tabsHeight,
        }
  ) as CSSProperties | undefined;
  return (
    <div
      style={style}
      className={cx(
        "absolute right-3 left-3 z-[4]",
        aboveTabs
          ? "bottom-[calc(var(--save-tabs,0px)+var(--s-2))]"
          : "bottom-3",
        className,
      )}
    >
      {children}
    </div>
  );
}

/**
 * Room at the foot of the scrolling content while the bar is shown, so the
 * last row can scroll clear of it. Put it on the content while the bar shows.
 */
export const saveRoom =
  "pb-[calc(var(--control-h-sm)+var(--s-4)+2px+var(--s-6)+var(--s-3)+var(--save-tabs,0px))]";

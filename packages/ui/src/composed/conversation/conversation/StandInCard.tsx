import {
  ChatCircle,
  ClockCounterClockwise,
  House,
  Sparkle,
  SquaresFour,
  Timer,
  X,
} from "@heem/assets/icons";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";

// Stories only: a stand-in for the Card, which another thread builds.
// It shows an icon, never a character.

/**
 * The room the tab bar takes at the foot of a narrow screen: the bar (62)
 * and its inset under it (12), the page's `--tab-bar-space`.
 */
export const tabBarSpace = "74px";

/** Stories only: a stand-in for the tab bar, which another thread builds. */
export function StandInTabBar() {
  const tabs = [
    { label: "Overview", icon: House },
    { label: "Juno", icon: Sparkle },
    { label: "Timeline", icon: ClockCounterClockwise },
    { label: "Chat", icon: ChatCircle, on: true },
    { label: "All", icon: SquaresFour },
  ];
  return (
    <Glass
      thick
      className="absolute right-2 bottom-3 left-2 z-[3] flex rounded-xl p-1"
    >
      {tabs.map((tab) => (
        <span
          key={tab.label}
          className={cx(
            "flex h-[calc(var(--s-12)+var(--s-1))] flex-1 flex-col items-center justify-center gap-1 pb-[calc(var(--s-1)*2-1px)] type-caption",
            tab.on ? "text-accent [font-weight:600]" : "text-text-2",
          )}
        >
          <Icon icon={tab.icon} small />
          {tab.label}
        </span>
      ))}
    </Glass>
  );
}

/**
 * Stories only: a stand-in for the sheet of a call, low on the screen above
 * the buttons. It fills its positioned screen: the dim layer, then the sheet.
 */
export function StandInCallSheet({
  centered,
  time = "04:32",
}: {
  /** In the middle of the screen, as over the idle screen; else low, above the call buttons. */
  centered?: boolean;
  time?: string;
}) {
  return (
    <div
      className={cx(
        "absolute top-[0] right-[0] bottom-[0] left-[0] z-[20] flex justify-center p-3",
        centered
          ? "items-center"
          : "items-end pb-[calc(var(--s-16)+var(--s-12))]",
      )}
    >
      <div className="absolute top-[0] right-[0] bottom-[0] left-[0] bg-[color-mix(in_srgb,var(--bg)_55%,transparent)] backdrop-blur-[calc(var(--s-1)*.75)]" />
      <Glass
        thick
        className="relative flex w-full max-w-[calc(var(--s-16)*6)] flex-col gap-3 rounded-xl p-4"
      >
        <span className="absolute top-[var(--s-2)] right-[var(--s-2)] z-[1]">
          <Button
            size="small"
            kind="quiet"
            iconOnly
            aria-label="Close"
            icon={<X />}
          />
        </span>
        <div className="flex items-center gap-2">
          <Icon icon={Timer} />
          <span className="type-body-strong">Pasta</span>
        </div>
        <div className="type-display [font-variant-numeric:tabular-nums]">
          {time}
        </div>
        <div className="flex gap-2 [&>button]:min-w-[0] [&>button]:px-2!">
          <Button>Pause</Button>
          <Button>+1 minute</Button>
          <Button kind="quiet">Cancel</Button>
        </div>
      </Glass>
    </div>
  );
}

/** A card as a row: an icon, two lines and one button. */
export function StandInRow({
  plain,
  ask,
}: {
  /** The plain form, on the control ground, as the stage column shows it. */
  plain?: boolean;
  /** A question instead of a timer. */
  ask?: boolean;
}) {
  return (
    <div
      className={cx(
        "flex items-center gap-3 rounded-md border border-solid border-line p-3",
        plain ? "bg-control" : "bg-surface",
      )}
    >
      <Icon icon={ask ? Sparkle : Timer} />
      <span className="flex min-w-[0] flex-1 flex-col">
        <span className="type-body-strong">{ask ? "Add milk?" : "Pasta"}</span>
        <span className="type-label text-text-2">
          {ask ? "Juno asks" : "Ends at 18:40"}
        </span>
      </span>
      <Button size="small" kind={ask ? "primary" : "default"}>
        {ask ? "Add" : "Pause"}
      </Button>
    </div>
  );
}

/** The large card: the full width of its place, for ten seconds. */
export function StandInLarge({ plain }: { plain?: boolean }) {
  return (
    <div
      className={cx(
        "flex flex-col gap-3 rounded-lg border border-solid border-line p-3",
        plain
          ? "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control)]"
          : "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--surface)]",
      )}
    >
      <div className="flex items-center gap-2">
        <Icon icon={Timer} />
        <span className="type-body-strong flex-1">Pasta</span>
        <span className="type-caption text-text-2">now</span>
      </div>
      <div className="type-title [font-variant-numeric:tabular-nums]">
        08:00
      </div>
      <div className="flex flex-wrap gap-2">
        <Button>Pause</Button>
        <Button>+1 minute</Button>
        <Button kind="quiet">Cancel</Button>
      </div>
    </div>
  );
}

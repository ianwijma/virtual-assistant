import { Sparkle, Timer } from "@heem/assets/icons";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";

// Stories only: a stand-in for the Card, which another thread builds.
// It shows an icon, never a character.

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

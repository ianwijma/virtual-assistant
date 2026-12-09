import { Bell, Envelope, Sparkle, Timer } from "@heem/assets/icons";
import type { NotificationKind } from "@heem/bridge";
import { Icon } from "@heem/ui";
import type { ReactNode } from "react";

/** The icon of a kind. */
export function kindIcon(kind: NotificationKind): ReactNode {
  switch (kind) {
    case "timer":
      return <Icon icon={Timer} />;
    case "approval":
    case "question":
      return <Icon icon={Sparkle} />;
    case "notification":
      return <Icon icon={Envelope} />;
    default:
      // QUESTION: reminder, refused_change and voice_match_report share the
      // bell until the visual design names an icon for each.
      return <Icon icon={Bell} />;
  }
}

/** "now" under a minute, then "N m", "N h", "N d". */
export function timeLabel(arrivedAt: number, now: number): string {
  const minutes = Math.floor((now - arrivedAt) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h`;
  return `${Math.floor(hours / 24)} d`;
}

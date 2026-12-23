import {
  ArrowsClockwise,
  Bell,
  Calendar,
  ChatCircle,
  QuestionMark,
  ShieldCheck,
  Timer,
  Warning,
  Waveform,
} from "@heem/assets/icons";
import type { NotificationKind } from "@heem/bridge";
import { Icon } from "@heem/ui";
import type { ReactNode } from "react";

/** The icon of a kind (decision 1174). The character is never an icon. */
export function kindIcon(kind: NotificationKind): ReactNode {
  switch (kind) {
    case "notification":
      return <Icon icon={Bell} />;
    case "reminder":
      return <Icon icon={Calendar} />;
    case "approval":
      return <Icon icon={ShieldCheck} />;
    case "question":
      // Phosphor has no speech bubble with a question mark: lay one over it.
      return (
        <span className="relative flex">
          <Icon icon={ChatCircle} />
          <span className="absolute inset-[0] flex items-center justify-center">
            <Icon icon={QuestionMark} style={{ width: "50%", height: "50%" }} />
          </span>
        </span>
      );
    case "timer":
      return <Icon icon={Timer} />;
    case "refused_change":
      return <Icon icon={Warning} />;
    case "voice_match_report":
      return <Icon icon={Waveform} />;
    case "update_notice":
      return <Icon icon={ArrowsClockwise} />;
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

import {
  ArrowsClockwise,
  Bell,
  type Icon,
  Question,
  Timer,
  Warning,
} from "@heem/assets/icons";
import type { NotificationKind } from "@heem/bridge";

/** The icon of each kind of notification. */
export const kindIcons: Record<NotificationKind, Icon> = {
  notification: Bell,
  reminder: Bell,
  approval: Question,
  question: Question,
  timer: Timer,
  refused_change: Warning,
  voice_match_report: Warning,
  update_notice: ArrowsClockwise,
};

/** One word for the kind, such as "Reminder". */
export const kindWords: Record<NotificationKind, string> = {
  notification: "Notification",
  reminder: "Reminder",
  approval: "Approval",
  question: "Question",
  timer: "Timer",
  refused_change: "Change",
  voice_match_report: "Voice",
  update_notice: "Update",
};

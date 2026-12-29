// The browser's own notifications as the screens see them: the card and the bar
// of the Overview, and the switch in Settings.
import { Banner, Button, Setting, Toggle } from "@heem/ui";
import { useSyncExternalStore } from "react";
import type {
  SystemNotifications,
  SystemNotificationsState,
} from "../platform/platform";

const subscribeNothing = () => () => {};
const unavailable = (): SystemNotificationsState => "unavailable";

export function useSystemNotificationsState(
  api: SystemNotifications | undefined,
): SystemNotificationsState {
  return useSyncExternalStore(
    api?.subscribe ?? subscribeNothing,
    api?.state ?? unavailable,
  );
}

/**
 * Above the list of the Overview: the card that offers them, or the bar that
 * says that the browser blocks them.
 */
export function SystemNotificationsNotice({
  api,
  wide,
}: {
  api: SystemNotifications | undefined;
  /** The list is at most so wide: this follows it. */
  wide: boolean;
}) {
  const state = useSystemNotificationsState(api);
  if (!api) return null;
  const width = wide ? "w-full max-w-[calc(var(--s-16)_*_10)]" : "";
  if (state === "offer") {
    return (
      <div
        className={`mb-3 flex flex-col gap-2 rounded-lg bg-surface p-4 ${width}`}
      >
        <span className="type-body-strong">Get notifications here</span>
        <span className="type-label text-text-2">
          This browser then shows them while Heem is open, also when you look at
          another tab.
        </span>
        <span className="flex justify-end gap-2 pt-1">
          <Button size="small" onClick={api.postpone}>
            Not now
          </Button>
          <Button size="small" kind="primary" onClick={api.turnOn}>
            Turn on
          </Button>
        </span>
      </div>
    );
  }
  if (state === "blocked_untold") {
    return (
      <Banner
        kind="warning"
        className={`mb-3 ${width}`}
        action={
          <Button size="small" onClick={api.acknowledgeBlocked}>
            OK
          </Button>
        }
      >
        This browser blocks notifications from Heem. You can allow them in the
        browser's settings for this site.
      </Banner>
    );
  }
  return null;
}

/** The words a search finds the row by. */
export const systemNotificationsWords = {
  title: "Notifications in this browser",
  description: "While Heem is open and you look at something else.",
  blocked:
    "This browser blocks them. Allow notifications for this site in the browser's settings, then come back.",
};

/** The switch of the Notifications group. It acts at once. */
export function SystemNotificationsSetting({
  api,
}: {
  api: SystemNotifications;
}) {
  const state = useSystemNotificationsState(api);
  if (state === "unavailable") return null;
  const isBlocked = state === "blocked" || state === "blocked_untold";
  const { title, description, blocked } = systemNotificationsWords;
  return (
    // Not `disabled` itself: its words say what to do, so they stay clear to read.
    <Setting title={title} description={isBlocked ? blocked : description}>
      <Toggle
        aria-label={title}
        checked={state === "on"}
        disabled={isBlocked}
        onCheckedChange={(on) => (on ? api.turnOn() : api.turnOff())}
      />
    </Setting>
  );
}

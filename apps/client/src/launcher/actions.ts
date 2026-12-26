import {
  Bell,
  ClipboardText,
  GearSix,
  type Icon,
  Microphone,
  MicrophoneSlash,
  Sparkle,
  Timer,
} from "@heem/assets/icons";
import { screenAreas } from "@heem/screens";

/** The views the launcher itself draws, besides the home list. */
export type LauncherListView = "notifications" | "timers" | "clipboard";

/** What an action may do to the app. */
export type LauncherContext = {
  /** Show one of the launcher's own views in place of the home list. */
  openView: (view: LauncherListView) => void;
  /** Leave the launcher for an area of the shared screens. */
  openArea: (key: string) => void;
  openSettings: () => void;
  assistantName: string;
};

/** One named command of the launcher. */
export type LauncherAction = {
  /** The stable name the usage is kept under, such as `open_settings`. */
  name: string;
  title: string;
  icon: Icon;
  /** An image of its own (an application's icon), drawn in place of `icon`. */
  iconUrl?: string;
  /** Other words that find it. */
  keywords: string[];
  /** The Ctrl key in plain words, such as `Ctrl ,`. */
  keys?: string;
  run: (context: LauncherContext) => void;
};

// The areas that already have an action of their own, or a view of the
// launcher: they are not listed a second time.
const areasWithOwnAction = new Set([
  "assistant",
  "clipboard",
  "settings",
  "timers",
]);

/** The microphone, as the launcher shows and mutes it. */
export type LauncherMicrophone = {
  muted: boolean;
  setMuted: (muted: boolean) => void;
  /** The global key that mutes, in plain words, such as `Ctrl Alt M`. */
  keys?: string;
};

/**
 * Mutes the microphone, or unmutes it when it is muted. It does what its title
 * says, also when the mute has changed since it was drawn.
 */
export function muteAction(microphone: LauncherMicrophone): LauncherAction {
  const { muted, setMuted, keys } = microphone;
  const shown = muted
    ? {
        title: "Unmute the microphone",
        icon: Microphone,
        run: () => setMuted(false),
      }
    : {
        title: "Mute the microphone",
        icon: MicrophoneSlash,
        run: () => setMuted(true),
      };
  return {
    name: "toggle_mute",
    keywords: ["mute", "unmute", "silence", "stop listening", "mic"],
    keys,
    ...shown,
  };
}

/**
 * The registry, in its fixed order (it breaks ties between equal use). The
 * assistant's name is part of one title, so the list is built for a name.
 * Without a microphone there is nothing to mute.
 */
export function launcherActions(
  assistantName: string,
  microphone?: LauncherMicrophone,
): LauncherAction[] {
  const areas: LauncherAction[] = screenAreas
    .filter((area) => !areasWithOwnAction.has(area.key))
    .map((area) => ({
      name: `open_area_${area.key}`,
      title: area.label,
      icon: area.icon,
      keywords: ["open", "area", "go to"],
      run: (context) => context.openArea(area.key),
    }));
  return [
    {
      name: "open_notifications",
      title: "Notifications",
      icon: Bell,
      keywords: ["alerts", "messages", "inbox"],
      run: (context) => context.openView("notifications"),
    },
    {
      name: "open_timers",
      title: "Timers",
      icon: Timer,
      keywords: ["alarms", "reminders", "countdown"],
      run: (context) => context.openView("timers"),
    },
    {
      name: "open_clipboard",
      title: "Clipboard",
      icon: ClipboardText,
      keywords: ["copy", "paste", "history", "copied"],
      run: (context) => context.openView("clipboard"),
    },
    {
      name: "open_settings",
      title: "Settings",
      icon: GearSix,
      keywords: ["preferences", "options", "configure"],
      keys: "Ctrl ,",
      run: (context) => context.openSettings(),
    },
    {
      name: "talk_to_assistant",
      title: `Talk to ${assistantName}`,
      icon: Sparkle,
      keywords: ["assistant", "voice", "call", "ask", assistantName],
      run: (context) => context.openArea("assistant"),
    },
    ...(microphone ? [muteAction(microphone)] : []),
    ...areas,
  ];
}

import type { AreaRequest } from "@heem/app-frame/screens";
import {
  Bell,
  ChatCircle,
  ClipboardText,
  ClockCounterClockwise,
  GearSix,
  type Icon,
  ListChecks,
  Microphone,
  MicrophoneSlash,
  Monitor,
  Plus,
  PushPin,
  Sparkle,
  Timer,
} from "@heem/assets/icons";
import type { HouseholdList } from "@heem/bridge";
import { type ListedConversation, listSlotKey } from "@heem/screens";

/** The lists the launcher itself draws, besides its first page. */
export type LauncherListView =
  | "notifications"
  | "clipboard"
  | "chats"
  | "lists";

/** An area to open, and what to do there. */
export type AreaToOpen = Omit<AreaRequest, "at">;

/** What an action may do to the app. */
export type LauncherContext = {
  /** Show one of the launcher's own lists in place of its first page. */
  openView: (view: LauncherListView) => void;
  /** Open an area inside the launcher. */
  openArea: (area: AreaToOpen) => void;
  /** Open the assistant's own window. */
  openAssistant: () => void;
  openSettings: () => void;
  /** Open the admin panel in the browser, signed in. */
  openAdminPanel: () => void;
  /** Choose which four areas and lists are the chips. */
  changeChips: () => void;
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
  return [
    {
      name: "open_notifications",
      title: "Notifications",
      icon: Bell,
      keywords: ["alerts", "messages", "inbox"],
      run: (context) => context.openView("notifications"),
    },
    {
      name: "open_area_chat",
      title: "Chats",
      icon: ChatCircle,
      keywords: ["conversations", "messages", "history"],
      run: (context) => context.openView("chats"),
    },
    {
      name: "new_chat",
      title: "New chat",
      icon: Plus,
      keywords: ["conversation", "message", "ask", assistantName],
      run: (context) => context.openArea({ key: "chat", conversation: "new" }),
    },
    {
      name: "open_area_lists",
      title: "Lists",
      icon: ListChecks,
      keywords: ["notes", "shopping", "groceries"],
      run: (context) => context.openView("lists"),
    },
    {
      name: "new_list",
      title: "New list",
      icon: Plus,
      keywords: ["note", "add"],
      run: (context) => context.openArea({ key: "lists", startNew: "list" }),
    },
    {
      name: "open_timers",
      title: "Timers",
      icon: Timer,
      keywords: ["alarms", "reminders", "countdown"],
      run: (context) => context.openArea({ key: "timers" }),
    },
    {
      name: "new_timer",
      title: "New timer",
      icon: Plus,
      keywords: ["countdown", "minutes", "add"],
      run: (context) => context.openArea({ key: "timers", startNew: "timer" }),
    },
    {
      name: "new_alarm",
      title: "New alarm",
      icon: Plus,
      keywords: ["wake", "clock", "add"],
      run: (context) => context.openArea({ key: "timers", startNew: "alarm" }),
    },
    {
      name: "new_reminder",
      title: "New reminder",
      icon: Plus,
      keywords: ["remember", "add"],
      run: (context) =>
        context.openArea({ key: "timers", startNew: "reminder" }),
    },
    {
      name: "open_area_timeline",
      title: "Timeline",
      icon: ClockCounterClockwise,
      keywords: ["agenda", "today", "calendar"],
      run: (context) => context.openArea({ key: "timeline" }),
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
      name: "open_admin_panel",
      title: "Admin panel",
      icon: Monitor,
      keywords: ["household", "people", "devices", "profile", "browser"],
      run: (context) => context.openAdminPanel(),
    },
    {
      name: "change_chips",
      title: "Change the four chips",
      icon: PushPin,
      keywords: ["pin", "pinned", "areas", "bar", "edit"],
      run: (context) => context.changeChips(),
    },
    {
      name: "talk_to_assistant",
      title: `Talk to ${assistantName}`,
      icon: Sparkle,
      keywords: ["assistant", "voice", "call", "ask", assistantName],
      run: (context) => context.openAssistant(),
    },
    ...(microphone ? [muteAction(microphone)] : []),
  ];
}

/**
 * An action for each list and each recent chat, found by its name. Before
 * anything is typed only the ones used before are listed.
 */
export function openOneActions(
  lists: readonly HouseholdList[],
  chats: readonly ListedConversation[],
): LauncherAction[] {
  return [
    ...lists.map(
      (list): LauncherAction => ({
        name: `open_list:${list.list_id}`,
        title: list.list_name,
        icon: ListChecks,
        keywords: ["list"],
        run: (context) => context.openArea({ key: listSlotKey(list.list_id) }),
      }),
    ),
    ...chats.map(
      (chat): LauncherAction => ({
        name: `open_chat:${chat.conversationId}`,
        title: chat.title,
        icon: ChatCircle,
        keywords: ["chat"],
        run: (context) => context.openArea({ key: "chat", conversation: chat }),
      }),
    ),
  ];
}

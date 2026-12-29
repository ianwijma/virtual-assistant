import {
  acknowledgeAction,
  readDeviceSetting,
  readOwnDeviceSettings,
  savePinnedAreas,
  sendActed,
  snoozeAction,
  useSignInEnded,
} from "@heem/app-frame/launcher";
import { openAdminPanel } from "@heem/app-frame/phone";
import type { AppUpdateApi, AppUpdateStatus } from "@heem/app-frame/platform";
import type { AreaRequest } from "@heem/app-frame/screens";
import { useAppUpdate } from "@heem/app-frame/settings";
import {
  ChatCircle,
  CloudSlash,
  ListChecks,
  MicrophoneSlash,
  Sparkle,
  Timer,
  WarningCircle,
} from "@heem/assets/icons";
import type { Bridge, HouseholdTimer, Notification } from "@heem/bridge";
import {
  chatsNotReadWords,
  defaultBarKeys,
  kindIcons,
  listIdOfSlotKey,
  listSlotKey,
  maybeReplied,
  maybeRepliedWords,
  opensEmail,
  pinnedAreasToKeys,
  placeInSlot,
  screenAreas,
  sortIntoSections,
  useApprovalAnswer,
  useConversationList,
  useHeemVersions,
  useListsCopy,
  useRefusedChanges,
} from "@heem/screens";
import {
  ActionPanel,
  AllAreasSheet,
  ApprovalButtons,
  ApprovalView,
  Banner,
  BannerSlot,
  Button,
  dropSheets,
  Field,
  Icon,
  LauncherFoot,
  type LauncherFootProps,
  LauncherHead,
  type LauncherResultGroup,
  type LauncherResultRow,
  LauncherResults,
  leaveSheets,
  type PanelAction,
  sheetsHoldInput,
} from "@heem/ui";
import { invoke } from "@tauri-apps/api/core";
import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import {
  agoLabel,
  ClipboardLauncherView,
} from "../clipboard/ClipboardLauncherView";
import {
  type AreaToOpen,
  type LauncherAction,
  type LauncherContext,
  type LauncherListView,
  type LauncherMicrophone,
  launcherActions,
  muteAction,
  openOneActions,
} from "./actions";
import {
  applicationActionPrefix,
  applicationActions,
  applicationsBeforeTyping,
  fetchApplicationIcons,
  fetchApplications,
  type LauncherApplication,
  launchApplication,
  nextIconBatch,
  startApplicationAndNoteUse,
} from "./applications";
import { EmailReply } from "./EmailReply";
import { emailReplies, useHeldReply } from "./emailReplies";
import { GlassPanel, LauncherBackdrop } from "./glass";
import { matchesCtrlHint } from "./keys";
import {
  announcePinnedAreas,
  onPinnedAreasChanged,
  onPinnedAreasRequest,
} from "./launcherHost";
import type { LauncherLayout } from "./layoutSizes";
import { orderActions } from "./order";
import { UpdateView, updateEnterWords } from "./UpdateView";
import type { LauncherUsage } from "./usage";
import { useDeliveredNotifications } from "./useDeliveredNotifications";
import { isRunningNow, timeLabel, useRunningTimers } from "./useRunningTimers";

// Opened again after this long, the launcher starts from its neutral state.
const rememberMs = 60_000;
// A reply with no answer and no refusal after this long gives the field back.
const replyWaitMs = 10_000;

/** `area`: an area of the shared screens, drawn inside the launcher. */
type View = "home" | LauncherListView | "notification" | "area" | "update";

export type LauncherViewProps = {
  bridge: Bridge;
  usage: LauncherUsage;
  /** The launcher is the screen on show. */
  active: boolean;
  /** The connection to the server is open; a reply waits while it is not. */
  signedIn?: boolean;
  assistantName: string;
  /** The signed-in person. Empty for none, who opens and answers no email. */
  personId?: string;
  personName: string;
  personAccent?: string;
  /** The microphone to mute. None: there is no action for it. */
  microphone?: LauncherMicrophone;
  /** Draws the area that was asked for last. `shown`: it is on show now. */
  renderArea?: (request: AreaRequest, shown: boolean) => ReactNode;
  /** Another part of the app opens this area now. A new `at` asks again. */
  areaAsked?: { key: string; at: number };
  /** The desktop client's own update. Without it nothing of it shows. */
  appUpdateApi?: AppUpdateApi;
  /** The settings window asks for the update screen. A new value asks again. */
  updateAsked?: number;
  /** Home does not know this computer any more: the first row sets it up. */
  setUpNeeded?: boolean;
  onOpenAssistant: () => void;
  onOpenSettings: () => void;
  onClose: () => void;
  /** The open view needs a window of this layout. */
  onLayoutChange?: (layout: LauncherLayout) => void;
};

/** One thing the highlighted row can do. The first one is the main action (Enter). */
type RowAction = {
  id: string;
  label: string;
  keyHint?: string;
  disabled?: boolean;
  reason?: string;
  run: () => void;
};

type Entry = { row: LauncherResultRow; actions: RowAction[] };
type EntryGroup = { label?: string; entries: Entry[] };

/**
 * Words can be sent back: it needs an answer, the application it came from
 * takes a reply, or it is of an email this person may open. An approval is
 * answered with Approve or Deny, never with words.
 */
function takesReply(notification: Notification, personId: string): boolean {
  if (notification.answer_text !== undefined) return false;
  if (notification.kind === "approval") return false;
  return (
    notification.needs_answer ||
    (notification.section !== "settled" &&
      (notification.forwarded_from?.can_reply === true ||
        opensEmail(notification, personId)))
  );
}

/** The text of a reply that did not reach the application, when there is one. */
function undeliveredReply(notification: Notification): string | undefined {
  return notification.forwarded_from?.undelivered_reply;
}

const enterHint = "↵";

const viewHints: Record<View, LauncherFootProps["hints"]> = {
  home: [
    { keys: enterHint, label: "Open" },
    { keys: ["Ctrl", "K"], label: "Actions" },
    { keys: "Esc", label: "Close" },
  ],
  notifications: [
    { keys: enterHint, label: "Open" },
    { keys: ["Ctrl", "K"], label: "Actions" },
    { keys: "Esc", label: "Back" },
  ],
  chats: [
    { keys: enterHint, label: "Open" },
    { keys: ["Ctrl", "N"], label: "New chat" },
    { keys: "Esc", label: "Back" },
  ],
  lists: [
    { keys: enterHint, label: "Open" },
    { keys: ["Ctrl", "N"], label: "New list" },
    { keys: "Esc", label: "Back" },
  ],
  area: [{ keys: "Esc", label: "Back" }],
  clipboard: [
    { keys: enterHint, label: "Copy" },
    { keys: ["Ctrl", "K"], label: "More" },
    { keys: "Esc", label: "Back" },
  ],
  notification: [
    { keys: ["Ctrl", "D"], label: "Done" },
    { keys: ["Ctrl", "L"], label: "Later" },
    { keys: "Esc", label: "Back" },
  ],
  update: [{ keys: "Esc", label: "Back" }],
};

/** Enter is the button of the update screen, where it has one. */
function updateHints(
  status: AppUpdateStatus | undefined,
  serverVersion: string | undefined,
): LauncherFootProps["hints"] {
  const label = status && updateEnterWords(status, serverVersion);
  return label
    ? [{ keys: enterHint, label }, ...viewHints.update]
    : viewHints.update;
}

const placeholders: Record<View, string> = {
  home: "Search commands and views",
  notifications: "Search notifications",
  chats: "Search chats",
  lists: "Search lists",
  // Words typed over an area search the first page.
  area: "Search commands and views",
  clipboard: "Search what you copied",
  notification: "Search notifications",
  update: "Search commands and views",
};

const timerWords = { timer: "Timer", alarm: "Alarm", reminder: "Reminder" };

function timerRow(
  item: HouseholdTimer,
  now: number,
  withTime: boolean,
): LauncherResultRow {
  return {
    id: `timer:${item.timer.timer_id}`,
    icon: Timer,
    title: item.timer.label || timerWords[item.timer.kind],
    description:
      item.state === "paused"
        ? "Paused"
        : item.state === "ringing"
          ? "Ringing"
          : item.state === "done"
            ? "Done"
            : undefined,
    time: withTime && item.state !== "done" ? timeLabel(item, now) : undefined,
  };
}

function matches(words: string, ...texts: string[]): boolean {
  const query = words.trim().toLowerCase();
  return (
    query === "" || texts.some((text) => text.toLowerCase().includes(query))
  );
}

/**
 * The launcher: the search line with the chips, the list of what is running
 * and of every action, the notification centre and the timers, in a clear
 * glass window. The keyboard stays in the search line.
 */
export function LauncherView({
  bridge,
  usage,
  active,
  signedIn = true,
  assistantName,
  personId = "",
  personName,
  personAccent,
  microphone,
  renderArea,
  areaAsked,
  appUpdateApi,
  updateAsked,
  setUpNeeded = false,
  onOpenAssistant,
  onOpenSettings,
  onClose,
  onLayoutChange,
}: LauncherViewProps) {
  const root = useRef<HTMLDivElement>(null);
  const version = useHeemVersions(bridge);
  const appUpdate = useAppUpdate(appUpdateApi);
  const closedAt = useRef<number | undefined>(undefined);
  const [view, setView] = useState<View>("home");
  // The clipboard has a preview beside its list, and an area its own columns:
  // the window widens for them.
  useEffect(
    () =>
      onLayoutChange?.(
        view === "clipboard" ? "wide" : view === "area" ? "area" : "list",
      ),
    [view],
  );
  // The area that was asked for last, and where Back goes from it. It stays drawn
  // while another view shows, so nothing typed in it is lost.
  const [area, setArea] = useState<{ request: AreaRequest; from: View }>();
  const { conversations: chats, known: chatsKnown } = useConversationList(
    bridge,
    personId === "" ? undefined : personId,
  );
  const { lists } = useListsCopy(bridge);
  const refusedChanges = useRefusedChanges(bridge);
  const [query, setQuery] = useState("");
  const [highlightedId, setHighlightedId] = useState<string | undefined>();
  const [panelOpen, setPanelOpen] = useState(false);
  const [readingId, setReadingId] = useState<string | undefined>();
  const [allOpen, setAllOpen] = useState(false);
  // The place among the chips (1 to 4) that gets another area, while the four
  // are changed in the sheet of all areas.
  const [chosenSlot, setChosenSlot] = useState<number | undefined>();
  const [adminError, setAdminError] = useState<string | undefined>();
  const [replyText, setReplyText] = useState("");
  // The words of each reply that did not go out, by notification, for as long as
  // the page lives: what a person typed is not lost by going back. They are not
  // there for who signs in after them.
  const unsentReplies = useRef(new Map<string, string>());
  const showNeutral = useCallback(() => {
    setView("home");
    setQuery("");
    setHighlightedId(undefined);
    setPanelOpen(false);
    setReadingId(undefined);
    setAllOpen(false);
    setReplyText("");
  }, []);
  // Nothing of the last person stays: not the open area, nor a word they typed.
  const closeNow = useRef(onClose);
  closeNow.current = onClose;
  const startClean = useCallback(() => {
    unsentReplies.current.clear();
    dropSheets();
    showNeutral();
    setArea(undefined);
    closeNow.current();
  }, [showNeutral]);
  useSignInEnded(bridge, startClean);
  const typeReply = (text: string) => {
    setReplyText(text);
    // An emptied field is a choice too: a reply that failed does not come back.
    if (readingId !== undefined) unsentReplies.current.set(readingId, text);
  };
  /** This text went out: the words of that reply go, unless they were changed. */
  const replyWentOut = (id: string, text: string) => {
    if (unsentReplies.current.get(id)?.trim() === text)
      unsentReplies.current.delete(id);
  };
  // The open notification is of an email: its reply goes out by email. Kept
  // when the notification goes away while the person types.
  const [readingEmail, setReadingEmail] = useState(false);
  const heldReply = useHeldReply(bridge, readingId ?? "");
  // The four chips: the main window's current four, from the first event on.
  const [pinnedKeys, setPinnedKeys] = useState<string[]>(defaultBarKeys);
  const [scores, setScores] = useState<ReadonlyMap<string, number>>(new Map());
  const [applications, setApplications] = useState<LauncherApplication[]>([]);
  // The applications' own icons, by desktop file ID, fetched for the rows on
  // show only (the desktop reads them off the window's thread).
  const [applicationIcons, setApplicationIcons] = useState<
    Record<string, string>
  >({});
  const iconsAsked = useRef(new Set<string>());
  const iconsWanted = useRef<string[]>([]);
  const iconsBusy = useRef(false);
  // Counts finished icon batches, so the next batch is asked for.
  const [, setIconsRound] = useState(0);
  const notifications = useDeliveredNotifications(bridge);
  // The reply sent and not yet settled: its message id, and its notification.
  const sentReply = useRef<
    | { id: number; notificationId: string; text: string; timeout: number }
    | undefined
  >(undefined);
  // The keyboard is in the reply field.
  const [replyFocused, setReplyFocused] = useState(false);
  // The notification whose reply the server refused, until it is sent again.
  const [refusedReplyTo, setRefusedReplyTo] = useState<string | undefined>();
  const { timers, now } = useRunningTimers(bridge, active);
  // Approve and Deny of the notification that is open.
  const approval = useApprovalAnswer(bridge, readingId ?? "", signedIn);

  const focusLine = () =>
    root.current
      ?.querySelector<HTMLInputElement>("[data-launcher-head] input")
      ?.focus();

  const focusReply = () =>
    root.current
      ?.querySelector<HTMLTextAreaElement>("[data-reply] textarea")
      ?.focus();

  const sendReply = (notification: Notification) => {
    const text = replyText.trim();
    // Not connected: the reply would be lost, so the draft and the read view stay.
    // One reply at a time: the next waits for the answer to this one.
    if (text === "" || !signedIn || sentReply.current) return;
    // Somebody replied before, or a reply did not arrive: no other is taken.
    if (notification.answer_text !== undefined) return;
    if (undeliveredReply(notification) !== undefined) return;
    setRefusedReplyTo(undefined);
    const id = sendActed(bridge, notification.notification_id, {
      type: "reply",
      text,
    });
    // The draft and the read view stay until the server shows the answer
    // (notifications.changed); a refusal (permission.denied) or a minute
    // without either gives the field back with the draft.
    sentReply.current = {
      id,
      notificationId: notification.notification_id,
      text,
      timeout: window.setTimeout(() => {
        sentReply.current = undefined;
      }, replyWaitMs),
    };
  };

  // The reply is settled: the answer shows on the notification.
  useEffect(() => {
    const sent = sentReply.current;
    if (!sent) return;
    const answered = notifications.find(
      (entry) => entry.notification_id === sent.notificationId,
    );
    const failed = answered && undeliveredReply(answered);
    const outcome = answered?.answer_text ?? failed;
    if (answered && outcome === undefined) return;
    window.clearTimeout(sent.timeout);
    sentReply.current = undefined;
    if (outcome === sent.text) replyWentOut(sent.notificationId, sent.text);
    // Another question may be open by now: its draft and view are not touched.
    if (readingId !== sent.notificationId) return;
    // The notification is gone, or another device replied first: the draft stays.
    // So do words that were changed after Send.
    if (outcome !== sent.text || replyText.trim() !== sent.text) return;
    setReplyText("");
    // The read view stays, and says that the reply did not arrive.
    if (failed !== undefined) {
      setReplyFocused(false);
      return;
    }
    showView("notifications");
    focusLine();
  }, [notifications]);

  // The words in the field went out: the server said so, or the notification
  // shows them as its answer after the connection dropped. Words that were
  // changed since stay, and EmailReply says that the earlier text was sent.
  const emailSent =
    readingEmail &&
    heldReply !== undefined &&
    replyText.trim() === heldReply.text &&
    (heldReply.state === "sent" ||
      notifications.some(
        (entry) =>
          entry.notification_id === readingId &&
          entry.answer_text === heldReply.text,
      ));
  useEffect(() => {
    if (!emailSent || readingId === undefined) return;
    emailReplies(bridge).forget(readingId);
    unsentReplies.current.delete(readingId);
    setReplyText("");
    if (view !== "notification") return;
    showView("notifications");
    focusLine();
  }, [emailSent]);

  // The server has the answer to the approval that was given here.
  const approvalAnswered =
    approval.sent !== undefined &&
    notifications.some(
      (entry) =>
        entry.notification_id === readingId && entry.answer_text !== undefined,
    );
  useEffect(() => {
    if (!approvalAnswered) return;
    showView("notifications");
    focusLine();
  }, [approvalAnswered]);

  // The server refused the reply: the draft stays, the field is given back, and a line
  // says that it was not sent.
  useEffect(
    () =>
      bridge.on("permission.denied", (_, envelope) => {
        const sent = sentReply.current;
        if (!sent || envelope.re !== sent.id) return;
        window.clearTimeout(sent.timeout);
        sentReply.current = undefined;
        setRefusedReplyTo(sent.notificationId);
      }),
    [bridge],
  );

  const refreshScores = () => {
    usage
      .scores()
      .then(setScores)
      .catch((error) => console.warn("launcher: could not read use", error));
  };

  // The installed applications are scanned again at each open, so installed
  // and removed ones are picked up.
  const refreshApplications = () => {
    fetchApplications()
      .then(setApplications)
      .catch((error) =>
        console.warn("launcher: could not read the applications", error),
      );
  };

  // The application rows ask for their icons in small batches, top rows
  // first, one batch at a time, once each: a long list gets every icon
  // without one big read.
  useEffect(() => {
    if (iconsBusy.current) return;
    const batch = nextIconBatch(iconsWanted.current, iconsAsked.current);
    if (batch.length === 0) return;
    iconsBusy.current = true;
    for (const id of batch) iconsAsked.current.add(id);
    fetchApplicationIcons(batch)
      .then((found) => {
        if (Object.keys(found).length > 0)
          setApplicationIcons((known) => ({ ...known, ...found }));
      })
      .catch((error) =>
        console.warn("launcher: could not read the application icons", error),
      )
      .finally(() => {
        iconsBusy.current = false;
        setIconsRound((round) => round + 1);
      });
  });

  // Opened: the neutral state after a minute away, the use read again and the
  // keyboard in the search line. Closed: the time is noted.
  useEffect(() => {
    if (!active) {
      closedAt.current = Date.now();
      return;
    }
    const away = closedAt.current;
    // A sheet with words that are not saved is still there after any time.
    const forgotten =
      away !== undefined &&
      Date.now() - away > rememberMs &&
      !sheetsHoldInput();
    if (forgotten) {
      dropSheets();
      showNeutral();
    }
    refreshScores();
    refreshApplications();
    // A sheet kept open in an area takes the keyboard, not the line.
    const sheet =
      !forgotten && view === "area"
        ? root.current?.querySelector<HTMLElement>('[role="dialog"]')
        : null;
    // The action panel kept open from before takes the keyboard too.
    const panelRoot = !forgotten
      ? root.current?.querySelector<HTMLElement>("[data-action-panel]")
      : null;
    const panel =
      panelRoot?.querySelector<HTMLElement>("input") ??
      panelRoot?.querySelector<HTMLElement>('[role="menuitem"]') ??
      // Without an action, such as no device to send to, the menu itself.
      panelRoot?.querySelector<HTMLElement>('[role="menu"]');
    if (sheet) sheet.focus();
    else if (panel) panel.focus();
    else if (view === "area" && !forgotten) return enterArea();
    else focusLine();
  }, [active]);

  // The four are known once the saved ones are read or the main window has
  // told them. Until then the defaults here are not the person's four, and
  // the launcher does not answer a main window's ask with them.
  const pinnedKnown = useRef(false);
  useEffect(
    () =>
      onPinnedAreasChanged((keys) => {
        pinnedKnown.current = true;
        setPinnedKeys(keys);
      }),
    [],
  );
  useEffect(() => {
    let live = true;
    readOwnDeviceSettings(bridge)
      .then((own) => {
        if (!live || pinnedKnown.current) return;
        const keys = pinnedAreasToKeys(
          readDeviceSetting(own, "pinned_areas").value,
        );
        if (!keys) return;
        pinnedKnown.current = true;
        setPinnedKeys(keys);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [bridge]);
  // The four are changed here: shown at once, and saved one after the other on
  // the version that is there then.
  const pinnedSaves = useRef<Promise<void>>(Promise.resolve());
  const changePinned = (keys: string[]) => {
    pinnedKnown.current = true;
    setPinnedKeys(keys);
    // The bar of the main window follows, where that has the areas.
    announcePinnedAreas(keys);
    pinnedSaves.current = pinnedSaves.current
      .then(() => savePinnedAreas(bridge, keys))
      .catch((error) =>
        console.warn("launcher: could not save the chips", error),
      );
  };
  // A main window made again asks for the four shown here.
  const pinnedNow = useRef(pinnedKeys);
  pinnedNow.current = pinnedKeys;
  useEffect(
    () =>
      onPinnedAreasRequest(() =>
        pinnedKnown.current ? pinnedNow.current : undefined,
      ),
    [],
  );

  // The all-areas sheet opened: the keyboard goes to its first area.
  useEffect(() => {
    if (allOpen)
      root.current?.querySelector<HTMLElement>("[data-tile]")?.focus();
  }, [allOpen]);

  // A chip and a tile of the sheet open an area the same way.
  const openAreaKey = (key: string) => {
    if (key === "settings") onOpenSettings();
    else if (key === "assistant") onOpenAssistant();
    // The launcher's first page is the overview.
    else if (key === "overview") leaveArea(() => showView("home"));
    else if (key === "clipboard") leaveArea(() => showView("clipboard"));
    else if (key === "chat") leaveArea(() => showView("chats"));
    else if (key === "lists") leaveArea(() => showView("lists"));
    else openArea({ key });
  };

  /**
   * Every way out of an area. Words in a sheet that are not saved are asked about
   * first. The area stays drawn, so its sheet is closed here: out of sight it
   * would keep Esc and Tab.
   */
  const leaveArea = (go: () => void) => {
    if (view !== "area") return go();
    leaveSheets(() => {
      dropSheets();
      go();
    });
  };
  // Another part of the app asked for an area, such as the card of a timer.
  const openAsked = useRef(openAreaKey);
  openAsked.current = openAreaKey;
  useEffect(() => {
    if (!areaAsked) return;
    setAllOpen(false);
    openAsked.current(areaAsked.key);
  }, [areaAsked]);
  const openUpdate = () => {
    setAllOpen(false);
    leaveArea(() => showView("update"));
  };
  const askedUpdate = useRef(openUpdate);
  askedUpdate.current = openUpdate;
  useEffect(() => {
    if (updateAsked === undefined) return;
    // The window may get the focus after this: it must not start from home.
    closedAt.current = undefined;
    askedUpdate.current();
  }, [updateAsked]);
  const openArea = (wanted: AreaToOpen) =>
    leaveArea(() => {
      setArea({
        request: { ...wanted, at: Date.now() },
        // From one area to another, Back goes where the first came from.
        from: view === "area" ? (area?.from ?? "home") : view,
      });
      showView("area");
    });
  /**
   * The keyboard goes into the open area: in a chat to its bar, which may be
   * drawn a moment later, and else to the area itself, so that Tab goes on in it.
   */
  const enterArea = () => {
    const isChat = area?.request.key === "chat";
    let looksLeft = isChat ? 20 : 0;
    let timer: number | undefined;
    const enter = (isFirst: boolean) => {
      const place = root.current?.querySelector<HTMLElement>("[data-area]");
      // The part that scrolls, for the arrow keys.
      const page =
        place?.querySelector<HTMLElement>("[data-area-page]") ?? place;
      const now = document.activeElement;
      // A sheet or a field took it, or the person put it elsewhere meanwhile.
      if (!place || !page) return;
      if (now !== page && now !== place && place.contains(now)) return;
      if (!isFirst && !place.contains(now) && now !== document.body) return;
      const bar = isChat
        ? place.querySelector<HTMLElement>("textarea:not([disabled])")
        : null;
      if (bar) return bar.focus();
      page.focus({ preventScroll: true });
      if (looksLeft > 0) {
        looksLeft -= 1;
        timer = window.setTimeout(() => enter(false), 50);
      }
    };
    enter(true);
    return () => window.clearTimeout(timer);
  };
  useEffect(() => {
    if (view === "area" && active) return enterArea();
  }, [view, area]);

  // Arrows move over the tiles (three to a row); Enter on a tile is its click.
  const onSheetKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const step: Record<string, number> = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -3,
      ArrowDown: 3,
    };
    const by = step[event.key];
    if (by === undefined) return;
    const tiles = Array.from(
      event.currentTarget.querySelectorAll<HTMLElement>("[data-tile]"),
    );
    const at = tiles.indexOf(document.activeElement as HTMLElement);
    event.preventDefault();
    event.stopPropagation();
    tiles[Math.min(tiles.length - 1, Math.max(0, at + by))]?.focus();
  };

  const showView = (next: View) => {
    setView(next);
    setReplyFocused(false);
    setQuery("");
    setHighlightedId(undefined);
    setPanelOpen(false);
  };

  const context: LauncherContext = {
    openView: showView,
    openArea,
    openAssistant: onOpenAssistant,
    openSettings: onOpenSettings,
    openAdminPanel: () => {
      setAdminError(undefined);
      void openAdminPanel(bridge, async (url) =>
        invoke("open_page", { url: await url }),
      ).then((result) => (result.ok ? onClose() : setAdminError(result.error)));
    },
    changeChips: () => {
      setChosenSlot(1);
      setAllOpen(true);
    },
  };

  const runAction = (action: LauncherAction) => {
    // An application's use is noted when it has started (startApplication).
    if (!action.name.startsWith(applicationActionPrefix))
      usage
        .used(action.name)
        .then(refreshScores)
        .catch((error) => console.warn("launcher: could not note use", error));
    action.run(context);
  };

  // An application leaves the launcher: start it, then hide the window. Only
  // a start that worked counts as a use.
  const startApplication = (desktopFileId: string) => {
    startApplicationAndNoteUse(
      launchApplication,
      (name) => usage.used(name),
      desktopFileId,
    )
      .then(refreshScores)
      .catch((error) =>
        console.warn("launcher: could not start the application", error),
      );
    onClose();
  };

  const notificationActions = (
    notification: Notification,
    reading: boolean,
  ): RowAction[] => {
    const leave = () => {
      if (reading) showView("notifications");
    };
    const open = () => {
      const id = notification.notification_id;
      setReadingId(id);
      setView("notification");
      setQuery("");
      setPanelOpen(false);
      setReadingEmail(opensEmail(notification, personId));
      // Words of a reply that did not go out are still there.
      const replies = emailReplies(bridge);
      const held = replies.get(id);
      if (notification.answer_text !== undefined)
        replyWentOut(id, notification.answer_text);
      if (held?.state === "sent") {
        replyWentOut(id, held.text);
        replies.forget(id);
      }
      setReplyText(
        unsentReplies.current.get(id) ??
          (held && held.state !== "sent" ? held.text : ""),
      );
    };
    // The full page has every button: Review a report, Copy code, Move to.
    const openPage = () => openArea({ key: "overview" });
    const isReport = notification.feedback_report_key !== undefined;
    return [
      ...(reading
        ? []
        : [
            {
              id: "open",
              label: isReport ? "Review" : "Open",
              keyHint: enterHint,
              run: isReport ? openPage : open,
            },
          ]),
      { id: "page", label: "Show all with buttons", run: openPage },
      // The read view puts the keyboard in the reply field.
      ...(takesReply(notification, personId)
        ? [
            {
              id: "reply",
              label: "Reply",
              keyHint: "Ctrl R",
              run: () => {
                if (reading) {
                  setPanelOpen(false);
                  focusReply();
                } else open();
              },
            },
          ]
        : []),
      {
        id: "acknowledge",
        label: "Acknowledge",
        keyHint: "Ctrl D",
        // A question that needs an answer cannot be acknowledged.
        disabled: notification.needs_answer,
        run: () => {
          sendActed(bridge, notification.notification_id, acknowledgeAction);
          leave();
        },
      },
      {
        id: "snooze",
        label: "Snooze until tomorrow morning",
        keyHint: "Ctrl L",
        run: () => {
          sendActed(bridge, notification.notification_id, snoozeAction);
          leave();
        },
      },
    ];
  };

  // Enter opens the timers, where one can be paused, changed and cancelled.
  const timerActions = (): RowAction[] => [
    {
      id: "open",
      label: "Open",
      keyHint: enterHint,
      run: () => openArea({ key: "timers" }),
    },
  ];

  /** A row of the lists or the chats: Enter opens it, Ctrl N starts a new one. */
  const oneOfMany = (
    row: LauncherResultRow,
    wanted: AreaToOpen,
    startNew: { label: string; area: AreaToOpen },
  ): Entry => ({
    row,
    actions: [
      {
        id: "open",
        label: "Open",
        keyHint: enterHint,
        run: () => openArea(wanted),
      },
      {
        id: "new",
        label: startNew.label,
        keyHint: "Ctrl N",
        run: () => openArea(startNew.area),
      },
    ],
  });
  const newChat = {
    label: "New chat",
    area: { key: "chat", conversation: "new" } satisfies AreaToOpen,
  };
  const newList = {
    label: "New list",
    area: { key: "lists", startNew: "list" } satisfies AreaToOpen,
  };

  // The rows of the open view.
  const buildGroups = (): EntryGroup[] => {
    // The clipboard view has its own rows, actions panel and keys.
    if (view === "clipboard") return [];
    if (view === "notifications") {
      const sections = sortIntoSections(notifications, now, "");
      const row = (notification: Notification): Entry => ({
        row: {
          id: notification.notification_id,
          icon: kindIcons[notification.kind],
          title: notification.title,
          description:
            undeliveredReply(notification) !== undefined
              ? `${notification.source_name}: your reply did not arrive`
              : maybeReplied(notification)
                ? maybeRepliedWords
                : notification.source_name,
        },
        actions: notificationActions(notification, false),
      });
      const keep = (list: Notification[]) =>
        list
          .filter((notification) =>
            matches(query, notification.title, notification.source_name),
          )
          .map(row);
      const refused = refusedChanges.changes.length;
      const refusedWords =
        refused === 1
          ? "A change was not saved"
          : `${refused} changes were not saved`;
      return [
        {
          entries:
            refused > 0 && matches(query, refusedWords)
              ? [
                  {
                    row: {
                      id: "refused-changes",
                      icon: WarningCircle,
                      title: refusedWords,
                      description: "Keep it, or use yours",
                    },
                    actions: [
                      {
                        id: "open",
                        label: "Open",
                        keyHint: enterHint,
                        run: () => openArea({ key: "overview" }),
                      },
                    ],
                  },
                ]
              : [],
        },
        { label: "Needs attention", entries: keep(sections.needsAttention) },
        { label: "Being worked on", entries: keep(sections.beingWorkedOn) },
        {
          label: "Settled",
          entries: keep(sections.settled.flatMap((day) => day.notifications)),
        },
      ];
    }
    if (view === "chats") {
      return [
        {
          entries: chats
            .filter((chat) => matches(query, chat.title))
            .map((chat) =>
              oneOfMany(
                {
                  id: chat.conversationId,
                  icon: ChatCircle,
                  title: chat.title,
                  age: agoLabel(chat.lastAt, now),
                },
                { key: "chat", conversation: chat },
                newChat,
              ),
            ),
        },
      ];
    }
    if (view === "lists") {
      return [
        {
          entries: lists
            .filter((list) => matches(query, list.list_name))
            .map((list) => {
              const left = list.lines.filter((line) => !line.ticked).length;
              return oneOfMany(
                {
                  id: list.list_id,
                  icon: ListChecks,
                  title: list.list_name,
                  description:
                    list.list_kind === "note"
                      ? "Note"
                      : `${left} of ${list.lines.length} left`,
                },
                { key: listSlotKey(list.list_id) },
                newList,
              );
            }),
        },
      ];
    }
    if (view === "notification" || view === "area" || view === "update")
      return [];
    // Home.
    // Before anything is typed only the applications started from here
    // before are listed, each counting a little less than an action; a search
    // lists every matching application in the usual order (decision 1920).
    const applicationList = applicationActions(
      applications,
      startApplication,
      applicationIcons,
    );
    const beforeTyping = applicationsBeforeTyping(applicationList, scores);
    const typing = query.trim() !== "";
    const ordered = orderActions(
      [
        // While muted the row on top unmutes, until something is typed.
        ...launcherActions(
          assistantName,
          microphone?.muted && !typing ? undefined : microphone,
        ),
        // One list or chat is found by its name, and listed once it was used.
        ...openOneActions(lists, chats).filter(
          (action) => typing || (scores.get(action.name) ?? 0) > 0,
        ),
        ...(typing ? applicationList : beforeTyping.actions),
      ],
      typing ? scores : beforeTyping.scores,
      query,
    );
    iconsWanted.current = ordered
      .filter((action) => action.name.startsWith(applicationActionPrefix))
      .map((action) => action.name.slice(applicationActionPrefix.length));
    const groups: EntryGroup[] = [];
    if (setUpNeeded) {
      groups.push({
        entries: [
          {
            row: {
              id: "set-up",
              icon: WarningCircle,
              title: "Set up this computer again",
              description: "Home does not know it any more",
            },
            actions: [
              {
                id: "open",
                label: "Set up",
                keyHint: enterHint,
                run: onOpenSettings,
              },
            ],
          },
        ],
      });
    }
    if (query.trim() === "") {
      // On top while it is muted, so that Enter unmutes at once.
      if (microphone?.muted) {
        const unmute = muteAction(microphone);
        groups.push({
          entries: [
            {
              row: {
                id: "microphone-muted",
                icon: MicrophoneSlash,
                title: "Microphone muted",
                description: "Press Enter to unmute",
              },
              actions: [
                {
                  id: "unmute",
                  label: unmute.title,
                  keyHint: enterHint,
                  run: () => runAction(unmute),
                },
              ],
            },
          ],
        });
      }
      groups.push({
        label: "Running now",
        entries: timers.filter(isRunningNow).map((item) => ({
          row: timerRow(item, now, true),
          actions: timerActions(),
        })),
      });
    }
    if (ordered.length === 0) {
      groups.push({
        entries: [
          {
            row: { id: "ask", icon: Sparkle, title: `Ask ${assistantName}` },
            actions: [
              {
                id: "open",
                label: `Ask ${assistantName}`,
                keyHint: enterHint,
                run: onOpenAssistant,
              },
            ],
          },
        ],
      });
    } else {
      groups.push({
        label: query.trim() === "" ? "All actions, most used first" : undefined,
        entries: ordered.map((action) => ({
          row: {
            id: action.name,
            icon: action.icon,
            iconUrl: action.iconUrl,
            title: action.title,
            keys: action.keys?.split(" "),
          },
          actions: [
            {
              id: "open",
              label: "Run",
              keyHint: enterHint,
              run: () => runAction(action),
            },
          ],
        })),
      });
    }
    return groups;
  };

  const groups = buildGroups();
  const flat = groups.flatMap((group) => group.entries);
  const reading = readingId
    ? notifications.find(
        (notification) => notification.notification_id === readingId,
      )
    : undefined;
  // What the person types never goes away under them: the field stays when the
  // notification is settled, answered, closed or removed elsewhere meanwhile.
  const replying =
    view === "notification" &&
    ((reading !== undefined && takesReply(reading, personId)) ||
      replyFocused ||
      replyText.trim() !== "");
  const answeredByOther =
    reading?.answer_text !== undefined &&
    // An email reply that is on its way, or may have gone out, says so itself.
    !(readingEmail && heldReply !== undefined) &&
    replyText.trim() !== "" &&
    replyText.trim() !== reading.answer_text;
  // It opened: the keyboard goes to its reply field.
  useEffect(() => {
    if (replying) focusReply();
  }, [replying, readingId]);
  const currentId =
    flat.find((entry) => entry.row.id === highlightedId)?.row.id ??
    flat[0]?.row.id;
  const currentEntry: { actions: RowAction[] } | undefined =
    view === "notification"
      ? reading
        ? { actions: notificationActions(reading, true) }
        : undefined
      : flat.find((entry) => entry.row.id === currentId);
  const panelActions: PanelAction[] = (currentEntry?.actions ?? []).map(
    (action) => ({
      id: action.id,
      label: action.label,
      keyHint: action.keyHint,
      disabled: action.disabled,
      reason: action.reason,
    }),
  );

  const resultGroups: LauncherResultGroup[] = groups.map((group) => ({
    label: group.label,
    rows: group.entries.map((entry) => entry.row),
  }));

  const closePanel = () => {
    setPanelOpen(false);
    // The action just chosen (Reply) may have put the keyboard elsewhere.
    if (
      root.current
        ?.querySelector("[data-reply]")
        ?.contains(document.activeElement)
    )
      return;
    focusLine();
  };

  const chooseFromPanel = (id: string) => {
    currentEntry?.actions.find((action) => action.id === id)?.run();
  };

  // Esc with no words: one view back, then the launcher closes.
  const back = () => {
    if (view === "area") leaveArea(() => showView(area?.from ?? "home"));
    else if (view === "notification") showView("notifications");
    else if (view !== "home") showView("home");
    else onClose();
  };

  // Esc works wherever the keyboard is, also after a click beside the search
  // line. The line, a panel and a sheet take the key first and say so.
  const escapeNow = useRef(() => {});
  escapeNow.current = () => {
    // Changing the four ends first; the sheet of all areas stays.
    if (allOpen && chosenSlot !== undefined) {
      setChosenSlot(undefined);
      return;
    }
    if (query !== "") setQuery("");
    else back();
    focusLine();
  };
  useEffect(() => {
    if (!active) return;
    const onEscape = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      escapeNow.current();
    };
    window.addEventListener("keydown", onEscape);
    return () => window.removeEventListener("keydown", onEscape);
  }, [active]);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    // An area has its own keys and fields.
    if (panelOpen || event.defaultPrevented || view === "area") return;
    // A list with nothing in it has no row to start a new one from.
    if (event.ctrlKey && event.key.toLowerCase() === "n" && flat.length === 0) {
      const startNew =
        view === "chats" ? newChat : view === "lists" ? newList : undefined;
      if (startNew) {
        event.preventDefault();
        openArea(startNew.area);
        return;
      }
    }
    const inLine = event.target instanceof HTMLInputElement;
    if (event.ctrlKey && !event.altKey && event.key.toLowerCase() === "k") {
      event.preventDefault();
      if (panelActions.length > 0) setPanelOpen(true);
      return;
    }
    if (event.ctrlKey) {
      const action = currentEntry?.actions.find(
        (one) =>
          !one.disabled &&
          one.keyHint !== undefined &&
          matchesCtrlHint(one.keyHint, event),
      );
      if (action) {
        event.preventDefault();
        action.run();
      }
      return;
    }
    // The clipboard view owns the arrow keys and Enter itself.
    if (!inLine || view === "clipboard") return;
    // The update screen has no rows: the arrows scroll its changes, and Enter
    // is its button.
    if (view === "update") {
      const changes = root.current?.querySelector("[data-update-changes]");
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        changes?.scrollBy({ top: event.key === "ArrowDown" ? 48 : -48 });
      } else if (event.key === "PageDown" || event.key === "PageUp") {
        event.preventDefault();
        const page = changes?.clientHeight ?? 0;
        changes?.scrollBy({ top: event.key === "PageDown" ? page : -page });
      } else if (event.key === "Enter" && !event.repeat) {
        event.preventDefault();
        root.current
          ?.querySelector<HTMLElement>("[data-update-enter]")
          ?.click();
      }
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const at = flat.findIndex((entry) => entry.row.id === currentId);
      const next = Math.min(
        flat.length - 1,
        Math.max(0, at + (event.key === "ArrowDown" ? 1 : -1)),
      );
      setHighlightedId(flat[next]?.row.id);
    } else if (event.key === "Enter") {
      event.preventDefault();
      currentEntry?.actions[0]?.run();
    }
  };

  const chips = pinnedKeys.flatMap((key) => {
    const pinned = screenAreas.find((one) => one.key === key);
    // A list on the bar has a chip of its own.
    const list = lists.find((one) => one.list_id === listIdOfSlotKey(key));
    const name = pinned?.label ?? list?.list_name;
    return name === undefined
      ? []
      : [
          {
            id: key,
            name,
            icon: <Icon icon={pinned?.icon ?? ListChecks} />,
            placeholder: placeholders[view],
          },
        ];
  });
  // The chip of what is open.
  const openKey = view === "area" ? area?.request.key : view;
  const chosenChip =
    openKey === "home"
      ? "overview"
      : openKey === "chats"
        ? "chat"
        : chips.some((chip) => chip.id === openKey)
          ? openKey
          : openKey && listIdOfSlotKey(openKey) !== undefined
            ? "lists"
            : openKey;

  const emptyWords: Partial<Record<View, string>> = {
    notifications: "No notifications.",
    chats: chatsKnown ? "No chats yet. Ctrl N starts one." : chatsNotReadWords,
    lists: "No lists yet. Ctrl N makes one.",
  };
  const nothingToShow = view !== "home" && flat.length === 0;

  let body: ReactNode;
  if (view === "notification") {
    body = (
      <div className="min-h-[0] flex-1 overflow-y-auto px-5 py-3">
        {reading?.approval_view && reading.answer_text === undefined ? (
          // A tool without a read-back of its own: label and value rows.
          <ApprovalView
            assistantName={reading.approval_view.assistant_name}
            description={reading.approval_view.tool_description}
            rows={reading.approval_view.rows}
            toolName={reading.approval_view.tool_name}
            sent={approval.sent}
            waiting={approval.waiting}
            note={approval.note}
            onApprove={() => approval.answer("approve")}
            onDeny={() => approval.answer("refuse")}
          />
        ) : reading ? (
          <>
            {/* An approval's title holds its rows as plain lines: keep the layout. */}
            <div className="type-heading whitespace-pre-wrap text-text">
              {reading.title}
            </div>
            <div className="type-caption mt-1 text-text-2">
              {reading.source_name}
            </div>
            <p className="type-body mt-3 whitespace-pre-wrap text-text">
              {reading.body}
            </p>
            {reading.answer_text !== undefined ? (
              <>
                <p className="type-body mt-3 whitespace-pre-wrap text-text-2">
                  {/* The household's email says who replied, not the words. */}
                  {readingEmail && reading.owner.type === "household"
                    ? reading.answer_text
                    : `Your answer: ${reading.answer_text}`}
                </p>
                {reading.waiting_for_source ? (
                  <p className="type-caption mt-1 flex items-center gap-1 text-text-2">
                    <Icon icon={CloudSlash} small />
                    Not sent yet. It goes out when the computer it came from is
                    back.
                  </p>
                ) : null}
                {answeredByOther ? (
                  <p className="type-caption mt-1 text-text-2">
                    This was answered first. Your text below was not sent.
                  </p>
                ) : null}
              </>
            ) : undeliveredReply(reading) !== undefined ? (
              <>
                <Banner kind="error" className="mt-3 rounded-md">
                  Your reply did not reach {reading.source_name}. The message is
                  no longer open there.
                </Banner>
                <p className="type-body mt-3 whitespace-pre-wrap text-text-2">
                  Your reply: {undeliveredReply(reading)}
                </p>
              </>
            ) : reading.kind === "approval" ? (
              // Its call is read back above: only Approve or Deny answers it.
              <div className="mt-3">
                <ApprovalButtons
                  sent={approval.sent}
                  waiting={approval.waiting}
                  note={approval.note}
                  onApprove={() => approval.answer("approve")}
                  onDeny={() => approval.answer("refuse")}
                />
              </div>
            ) : null}
          </>
        ) : (
          <p className="type-body text-text-2">This notification is gone.</p>
        )}
        {replying &&
        reading !== undefined &&
        reading.notification_id === refusedReplyTo &&
        reading.answer_text === undefined ? (
          <Banner kind="error" className="mt-3 rounded-md">
            Your reply was not sent. Please try again.
          </Banner>
        ) : null}
        {/* One place for every state, so a change never takes the keyboard. */}
        {replying ? (
          <div data-reply className="mt-3">
            {readingEmail && readingId !== undefined ? (
              <EmailReply
                key={readingId}
                bridge={bridge}
                notificationId={readingId}
                signedIn={signedIn}
                mayHaveGoneOut={reading !== undefined && maybeReplied(reading)}
                hasAnswer={reading?.answer_text !== undefined}
                text={replyText}
                onTextChange={typeReply}
                onFocusChange={setReplyFocused}
                onLeave={() => {
                  showView("notifications");
                  focusLine();
                }}
              />
            ) : (
              <Field
                multiline
                aria-label="Your reply"
                placeholder="Reply, then Enter to send"
                value={replyText}
                onValueChange={typeReply}
                onFocus={() => setReplyFocused(true)}
                onBlur={() => setReplyFocused(false)}
                onKeyDown={(event) => {
                  if (event.key === "Escape") {
                    event.preventDefault();
                    showView("notifications");
                    focusLine();
                    return;
                  }
                  if (event.key !== "Enter" || event.shiftKey) return;
                  event.preventDefault();
                  if (reading) sendReply(reading);
                }}
              />
            )}
          </div>
        ) : null}
      </div>
    );
  } else if (view === "clipboard") {
    body = (
      <ClipboardLauncherView
        bridge={bridge}
        query={query}
        active={active}
        onPasted={onClose}
      />
    );
  } else if (view === "update") {
    body =
      appUpdateApi && appUpdate ? (
        <UpdateView
          api={appUpdateApi}
          status={appUpdate}
          serverVersion={version.serverVersion}
          onActed={focusLine}
        />
      ) : (
        <div className="min-h-[0] flex-1" />
      );
  } else if (view !== "area") {
    body = (
      <LauncherResults
        groups={resultGroups}
        highlightedId={currentId}
        query={query}
        dense={view === "notifications"}
        enterHint
        empty={
          nothingToShow
            ? query.trim() === ""
              ? emptyWords[view]
              : `Nothing matches “${query.trim()}”.`
            : undefined
        }
        onChoose={(id) => {
          flat.find((entry) => entry.row.id === id)?.actions[0]?.run();
          focusLine();
        }}
        className="min-h-[0] flex-1"
      />
    );
  }

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the keys of the search line and its list are caught where they bubble up
    <div
      ref={root}
      className="compact relative h-full w-full"
      onKeyDown={onKeyDown}
    >
      <LauncherBackdrop />
      {/* The window is the panel: it fills the window (440 px wide, see LAUNCHER_NARROW_SIZE). */}
      <div className="relative h-full w-full">
        <GlassPanel className="flex h-full w-full flex-col overflow-hidden rounded-xl">
          <LauncherHead
            areas={chips}
            placeholder={placeholders[view]}
            value={query}
            onValueChange={(words) =>
              leaveArea(() => {
                // Words typed over an area search the first page.
                if (view === "area" || view === "update") setView("home");
                setQuery(words);
                setHighlightedId(undefined);
              })
            }
            // Tab also reaches the buttons of the update.
            tabGoesOn={
              view === "area" ||
              view === "update" ||
              (view === "home" && !!appUpdate?.offered)
            }
            // The chip of the open view is the chosen one.
            area={chosenChip}
            onAreaChange={(id) => {
              if (id === null) back();
              else openAreaKey(id);
            }}
            onAllChosen={() => setAllOpen(true)}
            onClose={back}
            onBack={view === "home" ? undefined : back}
          />
          {appUpdate && view === "home" ? (
            <BannerSlot open={!!appUpdate.offered} className="flex-none">
              <Banner
                kind="news"
                action={
                  <Button size="small" onClick={openUpdate}>
                    See what is new
                  </Button>
                }
              >
                Heem {appUpdate.offered?.version} is ready
              </Banner>
            </BannerSlot>
          ) : null}
          {adminError && view === "home" ? (
            <Banner kind="error" className="flex-none">
              {adminError}
            </Banner>
          ) : null}
          {body}
          {area && renderArea ? (
            <div
              data-area=""
              tabIndex={-1}
              className={
                view === "area" ? "min-h-[0] flex-1 outline-none" : "hidden"
              }
            >
              {renderArea(area.request, view === "area")}
            </div>
          ) : null}
          <LauncherFoot
            // The update screen names both versions itself, and the long line
            // for two that differ would push its hints out.
            version={
              view === "update" &&
              version.serverVersion !== undefined &&
              version.serverVersion !== version.appVersion
                ? undefined
                : version
            }
            person={{
              name: personName,
              initial: personName.trim().slice(0, 1).toUpperCase(),
              accentClass: `accent-${personAccent ?? "tide"}`,
            }}
            // With words in the search line Esc clears those first.
            hints={(view === "update"
              ? updateHints(appUpdate, version.serverVersion)
              : viewHints[view]
            ).map((hint) =>
              hint.keys === "Esc" && query !== ""
                ? { ...hint, label: "Clear" }
                : hint,
            )}
          />
        </GlassPanel>
        {panelOpen && panelActions.length > 0 ? (
          <ActionPanel
            groups={[{ actions: panelActions }]}
            fallback="no-blur"
            focusOnOpen
            data-action-panel=""
            onChoose={chooseFromPanel}
            onClose={closePanel}
            className="absolute right-3 bottom-[56px] z-10"
          />
        ) : null}
        {allOpen ? (
          // biome-ignore lint/a11y/noStaticElementInteractions: the arrow keys of the sheet's tiles are caught where they bubble up
          <div onKeyDown={onSheetKeyDown} className="contents">
            <AllAreasSheet
              // A list can be a chip too, so it is offered while they change.
              areas={
                chosenSlot === undefined
                  ? screenAreas
                  : [
                      ...screenAreas,
                      ...lists.map((list) => ({
                        key: listSlotKey(list.list_id),
                        label: list.list_name,
                        icon: ListChecks,
                      })),
                    ]
              }
              barKeys={pinnedKeys}
              editing={chosenSlot !== undefined}
              chosenSlot={chosenSlot}
              chosenKey={
                chosenSlot === undefined
                  ? undefined
                  : pinnedKeys[chosenSlot - 1]
              }
              slotTitle={(slot) => `Choose chip ${slot}`}
              onEdit={() => setChosenSlot(1)}
              onDone={() => setChosenSlot(undefined)}
              onClose={() => {
                setAllOpen(false);
                focusLine();
              }}
              onChoose={(chosen) => {
                if (chosenSlot !== undefined) {
                  // One of the four: that place is changed next.
                  const at = pinnedKeys.indexOf(chosen.key);
                  if (at >= 0) setChosenSlot(at + 1);
                  else
                    changePinned(
                      placeInSlot(pinnedKeys, chosenSlot, chosen.key),
                    );
                  return;
                }
                setAllOpen(false);
                openAreaKey(chosen.key);
              }}
            />
          </div>
        ) : null}
      </div>
    </div>
  );
}

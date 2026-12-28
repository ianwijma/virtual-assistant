import {
  CloudSlash,
  MicrophoneSlash,
  Sparkle,
  Timer,
} from "@heem/assets/icons";
import type { Bridge, HouseholdTimer, Notification } from "@heem/bridge";
import {
  defaultBarKeys,
  kindIcons,
  maybeReplied,
  maybeRepliedWords,
  opensEmail,
  pinnedAreasToKeys,
  screenAreas,
  sortIntoSections,
  useApprovalAnswer,
} from "@heem/screens";
import {
  ActionPanel,
  AllAreasSheet,
  ApprovalButtons,
  ApprovalView,
  Banner,
  Field,
  Icon,
  LauncherFoot,
  type LauncherFootProps,
  LauncherHead,
  type LauncherResultGroup,
  type LauncherResultRow,
  LauncherResults,
  type PanelAction,
} from "@heem/ui";
import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { ClipboardLauncherView } from "../clipboard/ClipboardLauncherView";
import { useSignInEnded } from "../notifications/useSignInEnded";
import {
  acknowledgeAction,
  sendActed,
  snoozeAction,
} from "../screens/notificationActions";
import { readOwnDeviceSettings } from "../screens/ownDeviceSettings";
import { readDeviceSetting } from "../screens/usePinnedAreas";
import {
  type LauncherAction,
  type LauncherContext,
  type LauncherListView,
  type LauncherMicrophone,
  launcherActions,
  muteAction,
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
import { onPinnedAreasChanged, onPinnedAreasRequest } from "./launcherHost";
import { orderActions } from "./order";
import { TimerSheet, timerSheetReason } from "./TimerSheet";
import type { LauncherUsage } from "./usage";
import { useDeliveredNotifications } from "./useDeliveredNotifications";
import { isRunningNow, timeLabel, useRunningTimers } from "./useRunningTimers";

// Opened again after this long, the launcher starts from its neutral state.
const rememberMs = 60_000;
// A reply with no answer and no refusal after this long gives the field back.
const replyWaitMs = 10_000;

type View = "home" | LauncherListView | "notification";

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
  /** A chip or an action chose an area of the shared screens. */
  onOpenArea: (key: string) => void;
  onOpenSettings: () => void;
  onClose: () => void;
  /** The view needs the wide window (a list with a preview beside it). */
  onWideChange?: (wide: boolean) => void;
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
  timers: [{ keys: "Esc", label: "Back" }],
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
};

const placeholders: Record<View, string> = {
  home: "Search commands and views",
  notifications: "Search notifications",
  timers: "Search timers",
  clipboard: "Search what you copied",
  notification: "Search notifications",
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
  onOpenArea,
  onOpenSettings,
  onClose,
  onWideChange,
}: LauncherViewProps) {
  const root = useRef<HTMLDivElement>(null);
  const closedAt = useRef<number | undefined>(undefined);
  const [view, setView] = useState<View>("home");
  // The clipboard has a preview beside its list: the window widens for it.
  useEffect(() => onWideChange?.(view === "clipboard"), [view]);
  const [query, setQuery] = useState("");
  const [highlightedId, setHighlightedId] = useState<string | undefined>();
  const [panelOpen, setPanelOpen] = useState(false);
  const [readingId, setReadingId] = useState<string | undefined>();
  const [sheetTimerId, setSheetTimerId] = useState<string | undefined>();
  const [allOpen, setAllOpen] = useState(false);
  const [replyText, setReplyText] = useState("");
  // The words of each reply that did not go out, by notification, for as long as
  // the page lives: what a person typed is not lost by going back. They are not
  // there for who signs in after them.
  const unsentReplies = useRef(new Map<string, string>());
  const forgetReplies = useCallback(() => {
    unsentReplies.current.clear();
    setReplyText("");
  }, []);
  useSignInEnded(bridge, forgetReplies);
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
    const forgotten = away !== undefined && Date.now() - away > rememberMs;
    if (forgotten) {
      setView("home");
      setQuery("");
      setHighlightedId(undefined);
      setPanelOpen(false);
      setReadingId(undefined);
      setAllOpen(false);
      setSheetTimerId(undefined);
      setReplyText("");
    }
    refreshScores();
    refreshApplications();
    // A timer sheet kept open from before takes the keyboard, not the line.
    const sheet =
      !forgotten && sheetTimerId !== undefined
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
    else if (key === "clipboard") showView("clipboard");
    else onOpenArea(key);
  };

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
    openArea: onOpenArea,
    openSettings: onOpenSettings,
    assistantName,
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
    return [
      ...(reading
        ? []
        : [{ id: "open", label: "Open", keyHint: enterHint, run: open }]),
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

  // Enter opens the timer sheet; the changes to the timer cannot be made from
  // the page yet (the server needs the record version only the core holds).
  const timerActions = (item: HouseholdTimer): RowAction[] => {
    const unavailable = (id: string, label: string, keyHint: string) => ({
      id,
      label,
      keyHint,
      disabled: true,
      reason: timerSheetReason,
      run: () => {},
    });
    return [
      {
        id: "open",
        label: "Open",
        keyHint: enterHint,
        run: () => {
          setSheetTimerId(item.timer.timer_id);
          setPanelOpen(false);
        },
      },
      unavailable("pause", "Pause", "Ctrl P"),
      unavailable("add-minute", "+1 minute", "Ctrl +"),
      unavailable("cancel", "Cancel", "Ctrl Backspace"),
    ];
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
      return [
        { label: "Needs attention", entries: keep(sections.needsAttention) },
        { label: "Being worked on", entries: keep(sections.beingWorkedOn) },
        {
          label: "Settled",
          entries: keep(sections.settled.flatMap((day) => day.notifications)),
        },
      ];
    }
    if (view === "timers") {
      return [
        {
          entries: timers
            .filter((item) =>
              matches(query, item.timer.label, timerWords[item.timer.kind]),
            )
            .map((item) => ({
              row: timerRow(item, now, true),
              actions: timerActions(item),
            })),
        },
      ];
    }
    if (view === "notification") return [];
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
        ...(typing ? applicationList : beforeTyping.actions),
      ],
      typing ? scores : beforeTyping.scores,
      query,
    );
    iconsWanted.current = ordered
      .filter((action) => action.name.startsWith(applicationActionPrefix))
      .map((action) => action.name.slice(applicationActionPrefix.length));
    const groups: EntryGroup[] = [];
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
          actions: [
            ...timerActions(item),
            {
              id: "show-timers",
              label: "Show timers",
              run: () => showView("timers"),
            },
          ],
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
                run: () => onOpenArea("assistant"),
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
    // A timer sheet on show closes first.
    if (sheetTimerId !== undefined) setSheetTimerId(undefined);
    else if (view === "notification") showView("notifications");
    else if (view !== "home") showView("home");
    else onClose();
  };

  // Esc works wherever the keyboard is, also after a click beside the search
  // line. The line, a panel and a sheet take the key first and say so.
  const escapeNow = useRef(() => {});
  escapeNow.current = () => {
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
    if (panelOpen || event.defaultPrevented) return;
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
    const area = screenAreas.find((one) => one.key === key);
    return area
      ? [
          {
            id: area.key,
            name: area.label,
            icon: <Icon icon={area.icon} />,
            placeholder: placeholders[view],
          },
        ]
      : [];
  });

  const emptyWords =
    view === "notifications"
      ? "No notifications."
      : view === "timers"
        ? "No timers."
        : undefined;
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
  } else {
    body = (
      <LauncherResults
        groups={resultGroups}
        highlightedId={currentId}
        query={query}
        dense={view === "notifications"}
        enterHint={view !== "timers"}
        empty={
          nothingToShow
            ? query.trim() === ""
              ? emptyWords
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
            onValueChange={(words) => {
              setQuery(words);
              setHighlightedId(undefined);
            }}
            // The chip of the open view is the chosen one.
            area={view}
            onAreaChange={(id) => {
              if (id === null) back();
              else openAreaKey(id);
            }}
            onAllChosen={() => setAllOpen(true)}
            onClose={back}
            onBack={view === "home" ? undefined : back}
          />
          {body}
          <LauncherFoot
            person={{
              name: personName,
              initial: personName.trim().slice(0, 1).toUpperCase(),
              accentClass: `accent-${personAccent ?? "tide"}`,
            }}
            // With words in the search line Esc clears those first.
            hints={viewHints[view].map((hint) =>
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
              areas={screenAreas}
              barKeys={pinnedKeys}
              onClose={() => {
                setAllOpen(false);
                focusLine();
              }}
              onChoose={(area) => {
                setAllOpen(false);
                openAreaKey(area.key);
              }}
            />
          </div>
        ) : null}
        <TimerSheet
          timer={timers.find((item) => item.timer.timer_id === sheetTimerId)}
          now={now}
          onClose={() => {
            setSheetTimerId(undefined);
            focusLine();
          }}
        />
      </div>
    </div>
  );
}

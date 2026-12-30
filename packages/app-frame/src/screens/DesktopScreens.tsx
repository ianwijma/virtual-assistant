import type {
  Bridge,
  ComposedCard,
  EmailDetails,
  EmailReference,
  EmailWordsPurpose,
  Notification,
  TimerKind,
} from "@heem/bridge";
import {
  AppLayout,
  AppSideBar,
  AssistantScreen,
  CallScreen,
  ChatScreen,
  type ConversationPeer,
  callTimeLabel,
  EmailCard,
  EmailSheetLayer,
  type EnrolmentApp,
  goneNotice,
  hasEmailButtons,
  hasUnseen,
  householdCards,
  type ListedConversation,
  ListsArea,
  listIdOfSlotKey,
  listSlotKey,
  notificationCards,
  type OpenedEmailActions,
  type OpenPanelPage,
  OverviewScreen,
  opensEmail,
  Placeholder,
  personPhotos,
  QuietFramed,
  QuietProvider,
  QuietTop,
  resolveBarKeys,
  StageScreen,
  screenAreas,
  TimelineScreen,
  TimersArea,
  timelineEntriesFromNotifications,
  useCallCaptions,
  useConversation,
  useConversationList,
  useEmailWords,
  useFeedbackReview,
  useHeemVersions,
  useListsCopy,
  useNotifications,
  useOpenedConversation,
  useRefusedChanges,
  useWidthClass,
} from "@heem/screens";
import {
  type AllAreasLink,
  Avatar,
  Banner,
  Button,
  CardHost,
  type CardHostParts,
  type ChatTextSize,
  FoldedCall,
  leaveSheets,
  type MediaPlayback,
  PlayingRow,
  type TabArea,
  useMusicPlayer,
} from "@heem/ui";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { createPortal } from "react-dom";
import { createSeenCards } from "../chat/seenCards";
import { useAdvancedHistory } from "../chat/useAdvancedHistory";
import { useCardLargeSeconds } from "../chat/useCardLargeSeconds";
import { unreachableWords, useCopyCode } from "../notifications/CopyCodeButton";
import { SystemNotificationsNotice } from "../notifications/systemNotifications";
import { usePlatform } from "../platform/PlatformProvider";
import { refusedSettingWords } from "../settings/refusedSettingWords";
import { sayMoreSetting } from "../settings/store";
import { useHouseholdDevices } from "../settings/useHouseholdDevices";
import type { MicrophoneMute } from "../settings/useMicrophoneMute";
import { AssistantFigure } from "./AssistantFigure";
import { EnrolmentCards } from "./EnrolmentCards";
import { LostCallNotice } from "./LostCallNotice";
import {
  acknowledgeAction,
  moveAction,
  sendActed,
  settleAction,
  snoozeAction,
} from "./notificationActions";
import { sidePersonOf } from "./sidePerson";
import { type MissingSound, stateOfTalking } from "./stateOfTalking";
import { usePeople } from "./usePeople";
import { usePinnedAreas } from "./usePinnedAreas";
import { signInOf, useSession } from "./useSession";
import { useShownAssistant } from "./useShownAssistant";
import { useTalking } from "./useTalking";
import { useTimerEntries } from "./useTimerEntries";

/** An area to open, and what to do there. A new `at` asks again. */
export type AreaRequest = {
  key: string;
  at: number;
  /** Lists: start a new one. Timers: a new one of this kind. */
  startNew?: "list" | TimerKind;
  /** Chat: open this conversation, or a new one. */
  conversation?: "new" | ListedConversation;
};

/**
 * A notification to open as a touch on its row in the Overview does, once it is
 * in the list, and not after `until`. A new object asks again.
 */
export type OpenRequest = { notificationId: string; until: number };

export type DesktopScreensProps = {
  bridge: Bridge;
  /** Set it together with the Overview in `areaRequest`. */
  openRequest?: OpenRequest;
  /** The area open at first. Left out: the Overview. */
  startArea?: string;
  /** Called when the person asks for Settings from the sheet or the side bar. */
  onOpenSettings?: () => void;
  /** Open this area now. A new `at` asks again for the same key. */
  areaRequest?: AreaRequest;
  /**
   * Draw the open area alone, without the bar and the frame: another window has
   * its own way to the areas (the launcher).
   */
  frameless?: boolean;
  /** The all-areas sheet is open (narrow only). Left out, the layout keeps it. */
  sheetOpen?: boolean;
  onSheetOpenChange?: (open: boolean) => void;
  /** Called whenever the open area changes, with its key. */
  /** `inPlace`: nobody went there, such as from a list that is gone. */
  onOpenKeyChange?: (key: string, inPlace?: boolean) => void;
  /** Links after the areas, in the all-areas sheet and the side bar. */
  links?: AllAreasLink[];
  /**
   * An admin without a GitHub token wants to add one: open the page for it.
   * Gives a sentence when that failed.
   */
  onAddGithubToken?: () => Promise<string | undefined>;
  /**
   * Opens the page of the admin panel that an answer is about. The same
   * function as long as the page lives. Without it no such button shows.
   */
  onOpenPanelPage?: OpenPanelPage;
  /**
   * Opens a feedback report somewhere else than in this app: a phone and a web
   * app have no review of their own.
   */
  onOpenReport?: (reportKey: string) => void;
  /** A chip beside the assistant's name on the assistant screen (wide). */
  speakerChip?: ReactNode;
  /** The written "Tap or say Hey" line on the assistant screen. Default true. */
  wakeHintShown?: boolean;
  /**
   * A household tablet: the side bar has no pencil to change the pinned four
   * and no person at its foot. Default false.
   */
  householdDevice?: boolean;
  /**
   * Whether the microphone and the speaker work, where the app around these
   * screens knows: a household computer and the web app.
   */
  listeningNow?: MissingSound;
  /**
   * A conversation is open that this screen did not start (a wake-word turn):
   * the assistant opens on the stage with the transcript column, Mute and End.
   */
  conversationOpen?: boolean;
  /**
   * Called whenever a call that a button started begins, with the id of its
   * `call.start`, or ends, with none.
   */
  onButtonCallChange?: (callStart: number | undefined) => void;
  /** The size of the text in the Chat area. Left out: medium. */
  chatTextSize?: ChatTextSize;
  /**
   * "Record" on a card of the assistant's area: opens the settings page
   * "Your voice". Left out: the cards are not shown.
   */
  onOpenYourVoice?: () => void;
  /** Which app draws the cards. Left out: the desktop. */
  enrolmentApp?: EnrolmentApp;
  /**
   * The mute of this computer's microphone, outside calls too. The app tells
   * the server of it. None on a phone and on a household device.
   */
  microphoneMute?: MicrophoneMute;
  /**
   * The assistant has a window of its own (a person's computer): these screens
   * have no area and no call for it, and open that window instead. `start`
   * also starts a conversation. The same object as long as the page lives.
   */
  assistantWindow?: {
    open: (start?: boolean) => void;
    /** That window owns the conversation: Chat here is its mirror. */
    peer?: ConversationPeer;
  };
  /**
   * Given while home cannot be reached in a way that the session does not tell.
   * The screens then say so, and "Try again" calls this.
   */
  onReachHome?: () => void;
  /**
   * Why talking does not work, for the top of whatever shows the call. Given
   * only during a call.
   */
  callNotice?: ReactNode;
  /**
   * Why the wake word is not heard, for the top of every area. A problem of a
   * call, and a call that was lost, go before it.
   */
  wakeWordNotice?: ReactNode;
  /**
   * A newer page can be loaded. Only what belongs to a call goes before it: a bar
   * that stays, such as that of a missing microphone, would hide it for good.
   */
  newerPageNotice?: ReactNode;
  /** This page now opens without home. Every other bar goes before it. */
  readyNotice?: ReactNode;
  /**
   * Told whether these screens show a bar about a call, so that a frame around
   * them (the household tablet) adds none of its own.
   */
  onCallNoticeChange?: (isShown: boolean) => void;
  /** The one playback of the app, kept above every page. */
  playback: MediaPlayback;
  /** Called for each card that arrives. */
  onCard: (composed: ComposedCard) => void;
  /** The small playing row was touched: show that player's card in Chat. */
  onOpenPlayer: (playerId: string) => void;
  /** Another page, such as Settings, stands in front of these screens. */
  covered?: boolean;
  /**
   * The place on that page for the folded call, so that a call never runs
   * without its Mute and End. The page makes it while `onLiveChange` says
   * that a call or conversation is on.
   */
  coveredCallPlace?: HTMLElement | null;
  onLiveChange?: (live: boolean) => void;
  /**
   * Words that were not sent wait in the bar of Chat: with what drops them. Or not
   * any more: with nothing.
   */
  onHoldsWordsChange?: (dropWords: (() => void) | undefined) => void;
  /** The call was unfolded on that page: the page makes way. */
  onUncover?: () => void;
};

/** The four of a household tablet with none saved: the assistant, Lists, Timeline and Chat. */
const householdBarKeys = ["assistant", "lists", "timeline", "chat"];

/** The four where the assistant has a window of its own. */
const windowBarKeys = ["overview", "lists", "timeline", "chat"];

/** An app that does not say otherwise hears the wake word. */
const alwaysHears = { subscribe: () => () => {}, get: () => true };

function notificationEmail(notificationId: string): EmailReference {
  return { kind: "notification", notification_id: notificationId };
}

/**
 * The shared screens on the desktop's real bridge: the bar of the four default
 * areas, the Overview, the assistant with its call, the Timeline and the Chat.
 * A call runs with the microphone off.
 */
export function DesktopScreens({
  bridge,
  startArea = "overview",
  onOpenSettings,
  areaRequest,
  openRequest,
  frameless = false,
  sheetOpen,
  onSheetOpenChange,
  onOpenKeyChange,
  links,
  onAddGithubToken,
  onOpenPanelPage,
  onOpenReport,
  speakerChip,
  wakeHintShown,
  householdDevice = false,
  listeningNow,
  conversationOpen = false,
  onButtonCallChange,
  chatTextSize,
  onOpenYourVoice,
  enrolmentApp = "desktop",
  microphoneMute,
  assistantWindow,
  onReachHome,
  callNotice,
  wakeWordNotice,
  newerPageNotice,
  readyNotice,
  onCallNoticeChange,
  playback,
  onCard,
  onOpenPlayer,
  covered = false,
  coveredCallPlace,
  onLiveChange,
  onHoldsWordsChange,
  onUncover,
}: DesktopScreensProps) {
  const {
    canTalk,
    hearsWakeWord: liveHearsWakeWord = alwaysHears,
    tellsLostCall,
    leftOutAreas,
    openCardPage,
    openEmailInMail,
    pageAddresses,
    systemNotifications,
  } = usePlatform();
  const hearsWakeWord = useSyncExternalStore(
    liveHearsWakeWord.subscribe,
    liveHearsWakeWord.get,
  );
  // An open list has an address of its own, so it is a key here too.
  const listsHaveKeys = pageAddresses !== undefined;
  // A page a card points at. The address may be private, so a failure is told
  // without it.
  const openPage = useCallback(
    (address: string) => {
      openCardPage(address).catch(() =>
        console.warn("the page a card points at could not be opened"),
      );
    },
    [openCardPage],
  );
  // Made once for a bridge: a new one draws every card afresh.
  const drawnFromHome = useMemo<CardHostParts>(
    () => ({
      householdCard: householdCards(bridge),
      notificationCard: notificationCards(bridge, function useConnected() {
        return useSession(bridge).signedIn;
      }),
      usePersonPhotos: personPhotos(bridge),
    }),
    [bridge],
  );
  const version = useHeemVersions(bridge);
  const musicPlayer = useMusicPlayer(playback);
  const [openKey, showArea] = useState(
    assistantWindow && startArea === "assistant" ? "overview" : startArea,
  );
  // Every way to another area, also the ones nobody touched, such as a wake
  // word: a sheet with words that are not saved asks first.
  const [setOpenKey] = useState(
    () => (key: string) => leaveSheets(() => showArea(key)),
  );
  const isInPlace = useRef(false);
  useEffect(() => {
    onOpenKeyChange?.(openKey, isInPlace.current);
    isInPlace.current = false;
  }, [openKey, onOpenKeyChange]);
  // What a request asked to start, once its area is open.
  const [started, setStarted] = useState<AreaRequest>();
  // The launcher asked for an area.
  useEffect(() => {
    if (!areaRequest) return;
    if (areaRequest.key === "assistant" && assistantWindow)
      assistantWindow.open();
    else
      leaveSheets(() => {
        showArea(areaRequest.key);
        setStarted(areaRequest);
      });
  }, [areaRequest, assistantWindow]);
  // The four on the bar: read from the `pinned_areas` setting, saved on change.
  const [savedBarKeys, changeBar] = usePinnedAreas(
    bridge,
    householdDevice ? householdBarKeys : undefined,
  );
  const { lists, loaded: listsLoaded } = useListsCopy(bridge);
  const openListId = listIdOfSlotKey(openKey);
  const isListGone =
    listsHaveKeys &&
    listsLoaded &&
    openListId !== undefined &&
    !lists.some((entry) => entry.list_id === openListId);
  useEffect(() => {
    if (!isListGone) return;
    isInPlace.current = true;
    showArea("lists");
  }, [isListGone]);
  // An assistant with a window of its own has no area here.
  const ownAreas = useMemo(
    () =>
      screenAreas.filter(
        ({ key }) =>
          !(assistantWindow && key === "assistant") &&
          !leftOutAreas?.includes(key),
      ),
    [assistantWindow, leftOutAreas],
  );
  // A list or an area that is gone falls back to the default of its place.
  const barKeys = useMemo(() => {
    const listIds = listsLoaded
      ? lists.map((entry) => entry.list_id)
      : savedBarKeys.flatMap((key) => listIdOfSlotKey(key) ?? []);
    return resolveBarKeys(
      savedBarKeys,
      new Set(listIds),
      householdDevice
        ? householdBarKeys
        : assistantWindow
          ? windowBarKeys
          : undefined,
      ownAreas,
    );
  }, [
    savedBarKeys,
    lists,
    listsLoaded,
    householdDevice,
    assistantWindow,
    ownAreas,
  ]);
  // The menu names a list only when it is on the bar.
  const menuKey =
    listsHaveKeys && openListId !== undefined && !barKeys.includes(openKey)
      ? "lists"
      : openKey;
  // The areas of the app, and a slot for each list on the bar.
  const listIcon = screenAreas.find((area) => area.key === "lists")?.icon;
  const areas = useMemo<TabArea[]>(
    () => [
      ...ownAreas,
      ...barKeys.flatMap((key) => {
        const listId = listIdOfSlotKey(key);
        if (listId === undefined || !listIcon) return [];
        const label =
          lists.find((entry) => entry.list_id === listId)?.list_name ?? "List";
        return [{ key, label, icon: listIcon }];
      }),
    ],
    [barKeys, lists, listIcon, ownAreas],
  );
  const [pinRequest, setPinRequest] = useState<
    { key: string; at: number } | undefined
  >();
  const [now, setNow] = useState(Date.now());
  const [assistantChat, setAssistantChat] = useState(false);
  const [captionsOn, setCaptionsOn] = useState(false);
  const caption = useCallCaptions(bridge);
  // The transcript column of a conversation this screen did not start. Each
  // begins with the column shown.
  const [turnChatShown, setTurnChatShown] = useState(true);
  const windowWidthClass = useWidthClass();
  // Without a side bar an area has the room for two columns sooner.
  const widthClass =
    frameless && windowWidthClass === "rail" ? "wide" : windowWidthClass;

  const session = useSession(bridge);
  const shown = useShownAssistant(bridge);
  const {
    assistantId,
    assistantName,
    call,
    buttonCall,
    live,
    talking,
    spokenOpen,
    muted,
    toggleMute,
    end: endConversation,
    lostCall,
    start,
    callAgain,
  } = useTalking(bridge, {
    shown,
    signedIn: session.signedIn,
    conversationOpen,
    microphoneMute,
  });
  const notifications = useNotifications(bridge);
  const refusedChanges = useRefusedChanges(bridge);
  // Asked only for a card that names some of them.
  const namedDevices = useHouseholdDevices(
    bridge,
    session.personId,
    session.signedIn,
    refusedChanges.changes.some(
      (change) => change.setting_key === sayMoreSetting,
    ),
  );
  const copyCode = useCopyCode(bridge, session.signedIn);
  // Reports are reviewed on the desktop only (decision 2044).
  const review = useFeedbackReview(
    bridge,
    enrolmentApp === "desktop" && !onOpenReport,
    onAddGithubToken,
  );
  const advanced = useAdvancedHistory(bridge, session.personId);
  const largeSeconds = useCardLargeSeconds(bridge);
  const [seenCards] = useState(createSeenCards);
  // A person's kept chats, on a device of their own.
  const chatOwner = householdDevice ? undefined : session.personId;
  const { conversations, known: chatsKnown } = useConversationList(
    bridge,
    chatOwner,
  );
  const {
    opened,
    open: openConversation,
    startNew: startConversation,
    leave: leaveConversation,
    sendInto,
  } = useOpenedConversation(bridge, chatOwner);
  // An opened chat keeps its own assistant, also when another one is shown since,
  // such as by its wake word. It stands in Chat alone: elsewhere what goes on
  // shows, and words go there.
  const chat = openKey === "chat" ? opened : undefined;
  const chatAssistantId = chat?.assistantId ?? assistantId;
  const chatAssistantName =
    shown.assistants.find((one) => one.assistantId === chatAssistantId)?.name ??
    assistantName;
  // Another assistant was picked: its own conversation shows.
  const pickAssistant = (id: string) => {
    leaveConversation();
    shown.pick(id);
  };
  const pick = shown.pick;
  const assistantIdNow = useRef(assistantId);
  assistantIdNow.current = assistantId;
  const openChat = useCallback(
    (wanted: ListedConversation) => {
      // One that is only read needs no assistant to answer.
      if (wanted.canGoOn && wanted.assistantId !== assistantIdNow.current)
        pick(wanted.assistantId);
      openConversation(wanted);
    },
    [pick, openConversation],
  );
  useEffect(() => {
    const wanted = started?.conversation;
    if (wanted === "new") startConversation(assistantIdNow.current);
    else if (wanted) openChat(wanted);
  }, [started, openChat, startConversation]);
  const conversation = useConversation(
    bridge,
    chatAssistantId,
    session.signedIn,
    onCard,
    {
      advanced,
      largeSeconds,
      onCardSeen: seenCards.tell,
      peer: assistantWindow?.peer,
      signIn: assistantWindow ? signInOf(session) : undefined,
      opened: chat,
      keepsOf: opened?.assistantId,
      sendInto: chat && sendInto,
      onOpenPanelPage,
    },
  );
  const emailWords = useEmailWords(
    bridge,
    chatAssistantId,
    // Refused words come back to a person; a household device stays as it is.
    householdDevice
      ? (text) => conversation.sendTyped(text)
      : conversation.sendTyped,
    chat && sendInto,
  );
  const { drop: dropEmail } = emailWords;
  // The email whose sheet is open.
  const [openedEmail, setOpenedEmail] = useState<EmailReference>();
  const [mailNotice, setMailNotice] = useState<string>();
  // Leaving Chat drops the email the next words were about.
  useEffect(() => {
    if (openKey !== "chat") dropEmail();
  }, [openKey, dropEmail]);
  const openEmail = (email: EmailReference) => {
    setMailNotice(undefined);
    setOpenedEmail(email);
  };
  const wordsAbout = (
    email: EmailReference,
    purpose: EmailWordsPurpose,
    from: string,
    subject: string,
  ) => {
    setOpenedEmail(undefined);
    // From elsewhere it is about what goes on, not about a chat that was open.
    if (openKey !== "chat") leaveConversation();
    setOpenKey("chat");
    emailWords.start({ about: { email, purpose }, from, subject });
  };
  const replyTo = (email: EmailReference, from: string, subject: string) =>
    wordsAbout(email, "reply", from, subject);
  // Reply on an Overview row: the row above the bar names the email itself.
  const replyFromRow = (notification: Notification) => {
    const email = notificationEmail(notification.notification_id);
    // The row's title is the sender.
    bridge.request("email.get", { email }).then(
      (answer) => {
        const found = (answer.body as { email?: EmailDetails | null }).email;
        if (!found) {
          setMailNotice(goneNotice);
          return;
        }
        replyTo(
          email,
          found.from_display || found.from_address,
          found.subject || "(no subject)",
        );
      },
      () => setMailNotice(unreachableWords),
    );
  };
  // What an opened email can do, in its sheet and large in Chat.
  const emailActions: OpenedEmailActions = {
    copyCode: copyCode.button,
    onReply: replyTo,
    onAsk: (email, from, subject) =>
      wordsAbout(email, "question", from, subject),
    onSummarise: (email) => {
      setOpenedEmail(undefined);
      setOpenKey("chat");
      // A summary goes into the conversation that goes on: that one shows. From
      // an open chat it is the one with the assistant of that chat.
      const by = chat?.canGoOn ? chat.assistantId : assistantId;
      if (by !== assistantId) pick(by);
      leaveConversation();
      emailWords.summarise(email, by);
    },
    // The phone keeps what it does today.
    onOpenInMail:
      enrolmentApp === "desktop" && openEmailInMail
        ? (messageIdHeader) => {
            setMailNotice(undefined);
            openEmailInMail(messageIdHeader).catch(() =>
              setMailNotice("No mail application could be opened."),
            );
          }
        : undefined,
  };
  const mailBanner = mailNotice ? (
    <Banner kind="error">{mailNotice}</Banner>
  ) : undefined;
  // What the cards an assistant composes can do in this app.
  const cardHostParts: CardHostParts = {
    ...drawnFromHome,
    openUrl: openPage,
    playback,
    covered,
    emailCard: (emailId, large) => (
      <EmailCard
        {...emailActions}
        bridge={bridge}
        email={{ kind: "email", email_id: emailId }}
        large={large}
        // Chat itself shows what came of Copy code.
        notice={openedEmail ? undefined : mailBanner}
        onOpen={openEmail}
      />
    ),
  };
  const emailSheet = openedEmail ? (
    <EmailSheetLayer
      {...emailActions}
      bridge={bridge}
      email={openedEmail}
      notice={
        <>
          {copyCode.notice}
          {mailBanner}
        </>
      }
      onClose={() => setOpenedEmail(undefined)}
    />
  ) : null;
  const chatNotice = emailWords.notice ? (
    <Banner kind="error">{emailWords.notice}</Banner>
  ) : opened?.problem === "gone" ? (
    <Banner kind="error">
      This chat is not kept any more. Start a new one, or open another.
    </Banner>
  ) : opened?.problem === "not_read" ? (
    <Banner kind="error">
      The earlier words could not be read. They come once home can be reached.
    </Banner>
  ) : opened?.canGoOn === false ? (
    <Banner>
      You can read this chat. Its assistant does not answer here any more.
    </Banner>
  ) : (
    copyCode.notice
  );
  const timerEntries = useTimerEntries(bridge);
  useEffect(() => {
    onButtonCallChange?.(buttonCall);
    // A screen that goes away takes no call with it that it still reports.
    return () => onButtonCallChange?.(undefined);
  }, [buttonCall, onButtonCallChange]);
  useEffect(() => {
    // The assistant's own window has its Mute and End.
    onLiveChange?.(talking && !assistantWindow);
    return () => onLiveChange?.(false);
  }, [talking, assistantWindow, onLiveChange]);
  const { holdsWords, dropWords } = emailWords;
  useEffect(() => {
    onHoldsWordsChange?.(holdsWords ? dropWords : undefined);
    return () => onHoldsWordsChange?.(undefined);
  }, [holdsWords, dropWords, onHoldsWordsChange]);
  // To talk to another assistant a person ends the call first: the name has no
  // menu while a call or a spoken conversation is on.
  const assistantChoice = {
    assistants: talking ? [] : shown.assistants,
    assistantId,
    onChooseAssistant: pickAssistant,
  };
  const chatOpen = call.callOn ? call.chatShown : turnChatShown;
  const toggleChat = () => {
    if (call.callOn) call.toggleChat();
    else setTurnChatShown(!turnChatShown);
  };
  // A conversation opens on the stage with its column shown.
  useEffect(() => {
    if (!conversationOpen) return;
    setTurnChatShown(true);
    setOpenKey("assistant");
  }, [conversationOpen, setOpenKey]);
  // Read again once the person is known, and when a screen or a call opens:
  // a photo uploaded since the last read shows then.
  const people = usePeople(
    bridge,
    `${session.personId ?? ""}|${openKey}|${call.callOn}`,
  );
  const me = people.find((entry) => entry.personId === session.personId);
  const personId = session.personId ?? "";

  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  const entries = useMemo(
    () => [...timelineEntriesFromNotifications(notifications), ...timerEntries],
    [notifications, timerEntries],
  );

  // What a touch on a row of the Overview opens here.
  const openRow = (notification: Notification) => {
    review.openReport(notification);
    // A new email opens its sheet.
    if (opensEmail(notification, personId)) {
      openEmail(notificationEmail(notification.notification_id));
    }
    // A notice about a list opens that list.
    if (notification.list_ref)
      setOpenKey(listSlotKey(notification.list_ref.list_id));
  };
  // The one still to open, for the browser's notification that was touched.
  const [toOpen, setToOpen] = useState<OpenRequest>();
  useEffect(() => setToOpen(openRequest), [openRequest]);
  useEffect(() => {
    if (!toOpen) return;
    // The person went elsewhere: nothing opens by itself when they come back.
    if (openKey !== "overview" || covered) return setToOpen(undefined);
    // Whose it is says whether an email opens.
    if (!session.personId) return;
    const wanted = notifications.find(
      (one) => one.notification_id === toOpen.notificationId,
    );
    if (!wanted) return;
    setToOpen(undefined);
    if (Date.now() > toOpen.until) return;
    // An email that is open goes, as for whoever touches another row.
    setOpenedEmail(undefined);
    openRow(wanted);
  }, [toOpen, openKey, covered, session.personId, notifications]);

  const sidePerson = sidePersonOf(me);
  const { name, initial } = sidePerson;
  const callPerson = { name, initial, photo: me?.photoUrl };
  const avatar = (
    <Avatar size={32} photo={me?.photoUrl} name={name}>
      {initial}
    </Avatar>
  );

  // Whether the chat's text of the reply is on the page, to time its tags by.
  // The narrow call screen only has captions, and the narrow assistant none.
  const replyTextShown =
    live && openKey === "assistant" && widthClass !== "narrow"
      ? chatOpen
      : widthClass !== "narrow" && assistantChat;
  // The newest assistant line of the committed transcript, in code points as
  // the server counts them.
  const newestReply = [...conversation.entries]
    .reverse()
    .find((entry) => entry.kind === "message" && entry.side === "assistant");
  const shownReply =
    replyTextShown &&
    newestReply?.kind === "message" &&
    typeof newestReply.text === "string"
      ? { id: newestReply.id, chars: [...newestReply.text].length }
      : undefined;
  const figure = (
    <AssistantFigure
      bridge={bridge}
      assistantId={assistantId}
      shownReply={shownReply}
      seenCards={seenCards}
    />
  );
  const callState = stateOfTalking(
    conversation.deviceState,
    { muted, listens: true },
    listeningNow,
  );
  const time = call.startedAt ? callTimeLabel(now - call.startedAt) : undefined;
  const startCall = () => {
    if (!canTalk) return;
    // Its own window has the conversation.
    if (assistantWindow) assistantWindow.open(true);
    else if (start()) setOpenKey("assistant");
  };
  // Only home back again can take the call.
  const isLostCallTold =
    tellsLostCall && lostCall !== undefined && session.signedIn;
  const notice =
    callNotice ??
    (isLostCallTold ? (
      <LostCallNotice
        onCallAgain={() => {
          if (callAgain()) setOpenKey("assistant");
        }}
      />
    ) : session.signedIn ? (
      (newerPageNotice ?? wakeWordNotice ?? readyNotice)
    ) : undefined);
  // The page in front of these screens shows the first with the folded call.
  const isCallNoticeShown = Boolean(callNotice || (isLostCallTold && !covered));
  useEffect(() => {
    onCallNoticeChange?.(isCallNoticeShown);
    return () => onCallNoticeChange?.(false);
  }, [isCallNoticeShown, onCallNoticeChange]);
  // Outside a call the sentence of an empty chat stays as it is.
  const isCallUnheard = live && listeningNow?.microphoneMissing;
  const callProps = {
    assistantName,
    figure,
    state: callState,
    time,
    // A household tablet has no person of its own: the chip comes from the voice.
    person: householdDevice ? undefined : callPerson,
    muted,
    onMute: toggleMute,
    onEnd: endConversation,
    captionsOn,
    caption,
    onToggleCaptions: () => setCaptionsOn((on) => !on),
  } as const;
  // While another area or page is open the call goes on, folded.
  const foldedCall =
    talking && !assistantWindow && (covered || openKey !== "assistant")
      ? {
          face: (
            <AssistantFigure
              bridge={bridge}
              assistantId={assistantId}
              faceSize={covered || widthClass === "narrow" ? 44 : 40}
              seenCards={seenCards}
            />
          ),
          name: assistantName,
          // Between two holds of the key the microphone is closed.
          state:
            !live && !muted && conversation.deviceState === "idle"
              ? ("ready" as const)
              : callState,
          onUnfold: () => {
            setOpenKey("assistant");
            if (covered) onUncover?.();
          },
          onMute: toggleMute,
          onEnd: endConversation,
        }
      : undefined;

  const open = screenAreas.find((area) => area.key === openKey);
  const stageOn = live && openKey === "assistant" && widthClass !== "narrow";
  // On a narrow screen Chat has the folded call at its top.
  const foldedInChat = widthClass === "narrow" && openKey === "chat";
  const person = householdDevice ? undefined : sidePerson;
  const coveredCall =
    covered && foldedCall && coveredCallPlace
      ? createPortal(
          <>
            {callNotice ? <div className="mb-2">{callNotice}</div> : null}
            <FoldedCall {...foldedCall} />
          </>,
          coveredCallPlace,
        )
      : null;

  const onOpen = (key: string) => {
    if (key === "settings" && onOpenSettings) {
      onOpenSettings();
      return;
    }
    setOpenKey(key);
  };

  if (stageOn) {
    return (
      <QuietProvider
        bridge={bridge}
        bannerElsewhere={householdDevice}
        onReachHome={onReachHome}
        notice={notice}
      >
        <CardHost parts={cardHostParts}>
          <StageScreen
            {...callProps}
            onChat={toggleChat}
            chatShown={chatOpen}
            sideBar={
              // A household tablet has no side bar on the stage.
              householdDevice
                ? undefined
                : (hide) => (
                    <AppSideBar
                      areas={areas}
                      barKeys={barKeys}
                      openKey={menuKey}
                      links={links}
                      person={person}
                      version={version}
                      onOpen={(key) => {
                        hide();
                        onOpen(key);
                      }}
                    />
                  )
            }
            speakerChip={speakerChip}
            entries={conversation.entries}
            microphoneMissing={isCallUnheard}
            textSize={chatTextSize}
            onSend={emailWords.send}
            draft={emailWords.draft}
            onDraftChange={emailWords.setDraft}
          />
          {emailSheet}
          {coveredCall}
        </CardHost>
      </QuietProvider>
    );
  }

  // An open call or conversation lies over it.
  const playingRow =
    musicPlayer && !(live && openKey === "assistant") ? (
      <PlayingRow
        playback={playback}
        player={musicPlayer}
        onOpen={onOpenPlayer}
      />
    ) : undefined;
  const areaPage = (
    <>
      {openKey === "overview" ? (
        <OverviewScreen
          notifications={notifications}
          assistantName={assistantName}
          canTalk={canTalk}
          wakeHintShown={hearsWakeWord}
          onTalk={() =>
            assistantWindow
              ? assistantWindow.open()
              : setOpenKey(canTalk ? "assistant" : "chat")
          }
          widthClass={widthClass}
          personId={personId}
          now={now}
          settledShown={!householdDevice}
          refused={{
            changes: refusedChanges.changes,
            nameOf: (id) => people.find((entry) => entry.personId === id)?.name,
            settingWords: refusedSettingWords(
              shown.assistants,
              namedDevices.devices,
            ),
            onKeep: refusedChanges.keep,
            onUseMine: refusedChanges.useMine,
          }}
          onAcknowledge={(id) => sendActed(bridge, id, acknowledgeAction)}
          onSnooze={(id) => sendActed(bridge, id, snoozeAction)}
          onSettle={(id) => sendActed(bridge, id, settleAction)}
          onMoveTo={(id, section) => sendActed(bridge, id, moveAction(section))}
          rowButtons={(notification) => {
            const reviewButton = review.reviewButton(notification);
            if (reviewButton) return reviewButton;
            const code = copyCode.rowButtons(notification);
            if (!hasEmailButtons(notification, personId)) return code;
            return (
              <>
                {code}
                <Button size="small" onClick={() => replyFromRow(notification)}>
                  Reply
                </Button>
              </>
            );
          }}
          notice={
            <>
              <SystemNotificationsNotice
                api={householdDevice ? undefined : systemNotifications}
                wide={widthClass !== "narrow"}
              />
              {copyCode.notice}
              {refusedChanges.failed ? (
                <Banner kind="error" className="mb-3">
                  Your change could not be made again.
                </Banner>
              ) : null}
              {mailNotice && !openedEmail ? (
                <Banner kind="error" className="mb-3">
                  {mailNotice}
                </Banner>
              ) : null}
            </>
          }
          onOpen={(notification) => {
            // Not in `openRow`: for a touch on the browser's notification the
            // frame opens the report itself.
            if (notification.feedback_report_key) {
              onOpenReport?.(notification.feedback_report_key);
            }
            openRow(notification);
          }}
        />
      ) : openKey === "timeline" ? (
        <TimelineScreen entries={entries} widthClass={widthClass} now={now} />
      ) : openKey === "assistant" ? (
        live && widthClass === "narrow" ? (
          <CallScreen
            {...callProps}
            speakerChip={speakerChip}
            onChat={() => setOpenKey("chat")}
          />
        ) : (
          <AssistantScreen
            assistantName={assistantName}
            {...assistantChoice}
            // A household device has no person of its own.
            avatar={householdDevice ? undefined : avatar}
            figure={figure}
            belowFigure={
              onOpenYourVoice ? (
                <EnrolmentCards
                  bridge={bridge}
                  app={enrolmentApp}
                  onRecord={onOpenYourVoice}
                />
              ) : undefined
            }
            widthClass={widthClass}
            onStartCall={canTalk ? startCall : undefined}
            unreachable={!session.signedIn}
            chatShown={assistantChat}
            onToggleChat={() =>
              // Narrow there is no column beside the figure.
              widthClass === "narrow"
                ? setOpenKey("chat")
                : setAssistantChat((shown) => !shown)
            }
            entries={conversation.entries}
            onSend={emailWords.send}
            draft={emailWords.draft}
            onDraftChange={emailWords.setDraft}
            onEnd={spokenOpen ? endConversation : undefined}
            speakerChip={speakerChip}
            wakeHintShown={(wakeHintShown ?? true) && hearsWakeWord}
          />
        )
      ) : openKey === "chat" ? (
        <ChatScreen
          assistantName={chatAssistantName}
          {...assistantChoice}
          assistantId={chatAssistantId}
          entries={conversation.entries}
          microphoneMissing={isCallUnheard}
          widthClass={widthClass}
          conversations={conversations}
          conversationsKnown={chatsKnown || householdDevice}
          openConversationId={opened?.conversationId}
          onOpenConversation={(id) => {
            const wanted = conversations.find(
              (one) => one.conversationId === id,
            );
            if (wanted) openChat(wanted);
          }}
          onNewConversation={
            chatOwner === undefined
              ? undefined
              : () =>
                  startConversation(
                    // One whose assistant is gone gives a new one no assistant.
                    chat?.canGoOn ? chat.assistantId : assistantId,
                  )
          }
          unreachable={!session.signedIn || opened?.canGoOn === false}
          onSend={emailWords.send}
          about={emailWords.about}
          onDropAbout={emailWords.drop}
          draft={emailWords.draft}
          onDraftChange={emailWords.setDraft}
          notice={chatNotice}
          onCall={canTalk && session.signedIn ? startCall : undefined}
          foldedCall={foldedInChat && !covered ? foldedCall : undefined}
          textSize={chatTextSize}
        />
      ) : openKey === "lists" || listIdOfSlotKey(openKey) !== undefined ? (
        <ListsArea
          // One area for all lists, where opening one changes the key.
          key={listsHaveKeys ? "lists" : openKey}
          bridge={bridge}
          now={now}
          widthClass={widthClass}
          openListId={openListId}
          onOpenListChange={
            listsHaveKeys
              ? (listId) =>
                  showArea(listId === undefined ? "lists" : listSlotKey(listId))
              : undefined
          }
          connected={session.signedIn}
          newRequest={started?.startNew === "list" ? started.at : undefined}
          onPin={
            // Without the bar there is nothing here to pin it to.
            householdDevice || frameless
              ? undefined
              : (listId) =>
                  setPinRequest({ key: listSlotKey(listId), at: Date.now() })
          }
        />
      ) : openKey === "timers" ? (
        <TimersArea
          bridge={bridge}
          now={now}
          widthClass={widthClass}
          newRequest={
            started?.startNew && started.startNew !== "list"
              ? { kind: started.startNew, at: started.at }
              : undefined
          }
        />
      ) : (
        <Placeholder name={open?.label ?? openKey} />
      )}
    </>
  );
  const layout = frameless ? (
    <div className="flex h-full min-h-[0] flex-col gap-2">
      <QuietTop />
      {/* It takes the keyboard when it opens, so that the arrows scroll it. */}
      <div
        data-area-page=""
        tabIndex={-1}
        className="relative min-h-[0] flex-1 overflow-y-auto outline-none [--safe-bottom:0px] [--safe-left:0px] [--safe-right:0px] [--safe-top:0px] [--tab-bar-room:var(--s-3)]"
      >
        <QuietFramed drawn>{areaPage}</QuietFramed>
      </div>
      {playingRow ? <div className="flex-none px-3">{playingRow}</div> : null}
    </div>
  ) : (
    <AppLayout
      areas={areas}
      barKeys={barKeys}
      openKey={menuKey}
      onOpen={onOpen}
      onBarChange={changeBar}
      pinRequest={pinRequest}
      sheetOpen={sheetOpen}
      onSheetOpenChange={onSheetOpenChange}
      links={links}
      widthClass={widthClass}
      dotKeys={
        hasUnseen(notifications, personId) || refusedChanges.changes.length > 0
          ? ["overview"]
          : []
      }
      person={person}
      version={version}
      pinsChangeable={!householdDevice}
      foldedCall={foldedInChat || covered ? undefined : foldedCall}
      playingRow={playingRow}
    >
      {areaPage}
    </AppLayout>
  );
  return (
    <QuietProvider
      bridge={bridge}
      bannerElsewhere={householdDevice}
      onReachHome={onReachHome}
      notice={notice}
    >
      <CardHost parts={cardHostParts}>
        {layout}
        {emailSheet}
        {review.sheet}
        {coveredCall}
      </CardHost>
    </QuietProvider>
  );
}

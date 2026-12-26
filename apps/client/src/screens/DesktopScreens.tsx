import type {
  Bridge,
  ComposedCard,
  EmailDetails,
  EmailReference,
  EmailWordsPurpose,
  Notification,
} from "@heem/bridge";
import {
  AppLayout,
  AppSideBar,
  AssistantScreen,
  CallScreen,
  ChatScreen,
  callTimeLabel,
  EmailCard,
  EmailSheetLayer,
  type EnrolmentApp,
  goneNotice,
  hasEmailButtons,
  hasUnseen,
  householdCards,
  ListsArea,
  listIdOfSlotKey,
  listSlotKey,
  notificationCards,
  type OpenedEmailActions,
  OverviewScreen,
  opensEmail,
  Placeholder,
  personPhotos,
  QuietProvider,
  resolveBarKeys,
  StageScreen,
  screenAreas,
  TimelineScreen,
  TimersArea,
  timelineEntriesFromNotifications,
  useCall,
  useCallCaptions,
  useConversation,
  useEmailWords,
  useFeedbackReview,
  useListsCopy,
  useNotifications,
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
  type MediaPlayback,
  PlayingRow,
  type SideBarPerson,
  type TabArea,
  useMusicPlayer,
} from "@heem/ui";
import { invoke } from "@tauri-apps/api/core";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { createSeenCards } from "../chat/seenCards";
import { useAdvancedHistory } from "../chat/useAdvancedHistory";
import { useCardLargeSeconds } from "../chat/useCardLargeSeconds";
import { unreachableWords, useCopyCode } from "../notifications/CopyCodeButton";
import { refusedSettingWords } from "../settings/refusedSettingWords";
import { sayMoreSetting } from "../settings/store";
import { useHouseholdDevices } from "../settings/useHouseholdDevices";
import type { MicrophoneMute } from "../settings/useMicrophoneMute";
import { AssistantFigure } from "./AssistantFigure";
import { EnrolmentCards } from "./EnrolmentCards";
import {
  acknowledgeAction,
  moveAction,
  sendActed,
  settleAction,
  snoozeAction,
} from "./notificationActions";
import { usePeople } from "./usePeople";
import { usePinnedAreas } from "./usePinnedAreas";
import { useSession } from "./useSession";
import { type ShownAssistant, useShownAssistant } from "./useShownAssistant";
import { useTimerEntries } from "./useTimerEntries";

export type DesktopScreensProps = {
  bridge: Bridge;
  /** The area open at first. Left out: the Overview. */
  startArea?: string;
  /** Called when the person asks for Settings from the sheet or the side bar. */
  onOpenSettings?: () => void;
  /** Open this area now. A new `at` asks again for the same key. */
  areaRequest?: { key: string; at: number };
  /** The all-areas sheet is open (narrow only). Left out, the layout keeps it. */
  sheetOpen?: boolean;
  onSheetOpenChange?: (open: boolean) => void;
  /** Called whenever the open area changes, with its key. */
  onOpenKeyChange?: (key: string) => void;
  /** Links after the areas, in the all-areas sheet and the side bar. */
  links?: AllAreasLink[];
  /**
   * An admin without a GitHub token wants to add one: open the page for it.
   * Gives a sentence when that failed.
   */
  onAddGithubToken?: () => Promise<string | undefined>;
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
  /** The call was unfolded on that page: the page makes way. */
  onUncover?: () => void;
};

/** The four of a household tablet with none saved: the assistant, Lists, Timeline and Chat. */
const householdBarKeys = ["assistant", "lists", "timeline", "chat"];

const accents = [
  "tide",
  "ember",
  "aurora",
  "moss",
  "blossom",
  "cherry",
  "graphite",
] as const;

function accentOf(value: unknown): SideBarPerson["accent"] {
  return accents.find((accent) => accent === value) ?? "tide";
}

// A page a card points at. The address may be private, so a failure is told
// without it.
function openPage(address: string) {
  invoke("open_page", { url: address }).catch(() =>
    console.warn("the page a card points at could not be opened"),
  );
}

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
  sheetOpen,
  onSheetOpenChange,
  onOpenKeyChange,
  links,
  onAddGithubToken,
  speakerChip,
  wakeHintShown,
  householdDevice = false,
  conversationOpen = false,
  onButtonCallChange,
  chatTextSize,
  onOpenYourVoice,
  enrolmentApp = "desktop",
  microphoneMute,
  playback,
  onCard,
  onOpenPlayer,
  covered = false,
  coveredCallPlace,
  onLiveChange,
  onUncover,
}: DesktopScreensProps) {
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
  const musicPlayer = useMusicPlayer(playback);
  const [openKey, setOpenKey] = useState(startArea);
  useEffect(() => onOpenKeyChange?.(openKey), [openKey, onOpenKeyChange]);
  // The launcher asked for an area.
  useEffect(() => {
    if (areaRequest) setOpenKey(areaRequest.key);
  }, [areaRequest]);
  // The four on the bar: read from the `pinned_areas` setting, saved on change.
  const [savedBarKeys, changeBar] = usePinnedAreas(
    bridge,
    householdDevice ? householdBarKeys : undefined,
  );
  const { lists, loaded: listsLoaded } = useListsCopy(bridge);
  // A list that is gone falls back to the default of its place.
  const barKeys = useMemo(
    () =>
      listsLoaded
        ? resolveBarKeys(
            savedBarKeys,
            new Set(lists.map((entry) => entry.list_id)),
            householdDevice ? householdBarKeys : undefined,
          )
        : savedBarKeys,
    [savedBarKeys, lists, listsLoaded, householdDevice],
  );
  // The areas of the app, and a slot for each list on the bar.
  const listIcon = screenAreas.find((area) => area.key === "lists")?.icon;
  const areas = useMemo<TabArea[]>(
    () => [
      ...screenAreas,
      ...barKeys.flatMap((key) => {
        const listId = listIdOfSlotKey(key);
        if (listId === undefined || !listIcon) return [];
        const label =
          lists.find((entry) => entry.list_id === listId)?.list_name ?? "List";
        return [{ key, label, icon: listIcon }];
      }),
    ],
    [barKeys, lists, listIcon],
  );
  const [pinRequest, setPinRequest] = useState<
    { key: string; at: number } | undefined
  >();
  const [now, setNow] = useState(Date.now());
  const [assistantChat, setAssistantChat] = useState(false);
  const [captionsOn, setCaptionsOn] = useState(false);
  const caption = useCallCaptions(bridge);
  // The mute and the transcript column of a conversation this screen did not
  // start. Each conversation begins unmuted, with the column shown.
  const [turnMuted, setTurnMuted] = useState(false);
  const [turnChatShown, setTurnChatShown] = useState(true);
  const widthClass = useWidthClass();

  const session = useSession(bridge);
  const shown = useShownAssistant(bridge);
  // A call keeps its assistant until it ends, also when that one is taken off
  // the device meanwhile.
  const [callAssistant, setCallAssistant] = useState<ShownAssistant>();
  const { assistantId = "", name: assistantName = "Assistant" } =
    callAssistant ?? shown;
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
    enrolmentApp === "desktop",
    onAddGithubToken,
  );
  const advanced = useAdvancedHistory(bridge, session.personId);
  const largeSeconds = useCardLargeSeconds(bridge);
  const [seenCards] = useState(createSeenCards);
  const conversation = useConversation(
    bridge,
    assistantId,
    session.signedIn,
    onCard,
    { advanced, largeSeconds, onCardSeen: seenCards.tell },
  );
  const emailWords = useEmailWords(bridge, assistantId, conversation.sendTyped);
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
      emailWords.summarise(email);
    },
    // The phone keeps what it does today.
    onOpenInMail:
      enrolmentApp === "desktop"
        ? (messageIdHeader) => {
            setMailNotice(undefined);
            invoke("open_email_in_mail", { messageIdHeader }).catch(() =>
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
  ) : (
    copyCode.notice
  );
  const timerEntries = useTimerEntries(bridge);
  // The id of the last `call.start`: a refusal of it, or the `voice.closed`
  // that ends its call, answers it.
  const startId = useRef<number | undefined>(undefined);
  const [callStart, setCallStart] = useState<number>();
  const call = useCall({
    onStart: () => {
      startId.current = bridge.send("call.start", { assistant: assistantId });
      setCallStart(startId.current);
    },
    onMute: (muted) => bridge.send("call.mute", { muted }),
    onEnd: () => bridge.send("call.end", {}),
  });
  const resetCall = call.reset;
  const buttonCall = call.callOn ? callStart : undefined;
  useEffect(() => {
    onButtonCallChange?.(buttonCall);
    // A screen that goes away takes no call with it that it still reports.
    return () => onButtonCallChange?.(undefined);
  }, [buttonCall, onButtonCallChange]);
  // Mute, the transcript column and End of the call, or of a conversation
  // this screen did not start (a wake-word turn): the server takes the same
  // messages for both.
  const live = call.callOn || conversationOpen;
  useEffect(() => {
    if (!call.callOn) setCallAssistant(undefined);
  }, [call.callOn]);
  // Words were spoken, and the conversation has not closed since: by the wake
  // phrase or the key, also where it does not open the stage.
  const [spokenOpen, setSpokenOpen] = useState(false);
  const talking = live || spokenOpen;
  useEffect(() => {
    onLiveChange?.(talking);
    return () => onLiveChange?.(false);
  }, [talking, onLiveChange]);
  // To talk to another assistant a person ends the call first: the name has no
  // menu while a call or a spoken conversation is on.
  const assistantChoice = {
    assistants: talking ? [] : shown.assistants,
    assistantId,
    onChooseAssistant: shown.pick,
  };
  const microphoneMuted = microphoneMute?.muted === true;
  // On a desktop with a microphone the app is the only one that tells the
  // server of a mute, so an older one never comes after a newer one. This page
  // asks the app, and shows what the server says.
  const muteConversation = microphoneMute?.setConversationMuted;
  const [mutedOnServer, setMutedOnServer] = useState(false);
  useEffect(() => {
    const stops = [
      bridge.on("voice.state", (state) =>
        setMutedOnServer(state.muted === true),
      ),
      // The conversation is gone with its session.
      bridge.on("session.connect_failed", () => setMutedOnServer(false)),
      bridge.on("session.welcome", () => setMutedOnServer(false)),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);
  const mutedHere = call.callOn ? call.muted : turnMuted;
  const muted =
    microphoneMuted || (muteConversation ? mutedOnServer : mutedHere);
  const chatOpen = call.callOn ? call.chatShown : turnChatShown;
  const toggleMute = () => {
    // Muted by the key, the tray or the launcher: that mute goes.
    if (microphoneMuted) {
      microphoneMute?.setMuted(false);
      return;
    }
    if (muteConversation) {
      muteConversation(!mutedOnServer);
      return;
    }
    if (call.callOn) {
      call.toggleMute();
      return;
    }
    setTurnMuted(!turnMuted);
    bridge.send("call.mute", { muted: !turnMuted });
  };
  const toggleChat = () => {
    if (call.callOn) call.toggleChat();
    else setTurnChatShown(!turnChatShown);
  };
  const endConversation = () => {
    if (call.callOn) call.endCall();
    else bridge.send("call.end", {});
    setSpokenOpen(false);
    setTurnMuted(false);
  };
  // A conversation opens on the stage, unmuted, with its column shown.
  useEffect(() => {
    if (!conversationOpen) return;
    setTurnMuted(false);
    setTurnChatShown(true);
    setOpenKey("assistant");
  }, [conversationOpen]);
  // The server refused the start, or the call is gone with the session: drop
  // the local call too.
  useEffect(() => {
    const ofThisCall = (re: number | undefined) =>
      re !== undefined && re === startId.current;
    const stops = [
      bridge.on("permission.denied", (_, envelope) => {
        if (ofThisCall(envelope.re)) resetCall();
      }),
      // Any other `voice.closed` leaves the call on: a typed turn in it that
      // ends, or the late end of an earlier call.
      bridge.on("voice.closed", (_, envelope) => {
        if (ofThisCall(envelope.re)) resetCall();
        setSpokenOpen(false);
        setTurnMuted(false);
      }),
      bridge.on("voice.text", (message) => {
        if (message.from === "heard") setSpokenOpen(true);
      }),
      // The connection dropped: the call is lost with it.
      bridge.on("session.connect_failed", () => {
        resetCall();
        setSpokenOpen(false);
      }),
      // A new session (after a lost connection) starts with no call.
      bridge.on("session.welcome", () => {
        resetCall();
        setSpokenOpen(false);
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, resetCall]);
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

  const name = me?.name ?? "";
  const initial = name.trim().slice(0, 1).toUpperCase();
  const accent = accentOf(me?.accent);
  const sidePerson: SideBarPerson = {
    name,
    initial,
    accent,
    photo: me?.photoUrl,
  };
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
  const callState: "listening" | "speaking" | "thinking" | "muted" = muted
    ? "muted"
    : conversation.deviceState === "speaking"
      ? "speaking"
      : conversation.deviceState === "thinking"
        ? "thinking"
        : "listening";
  const time = call.startedAt ? callTimeLabel(now - call.startedAt) : undefined;
  const startCall = () => {
    if (assistantId === "" || !session.signedIn) return;
    setCallAssistant({ assistantId, name: assistantName });
    call.startCall();
    setOpenKey("assistant");
  };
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
    talking && (covered || openKey !== "assistant")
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
      ? createPortal(<FoldedCall {...foldedCall} />, coveredCallPlace)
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
      <QuietProvider bridge={bridge} bannerElsewhere={householdDevice}>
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
                      openKey={openKey}
                      links={links}
                      person={person}
                      onOpen={(key) => {
                        hide();
                        onOpen(key);
                      }}
                    />
                  )
            }
            speakerChip={speakerChip}
            entries={conversation.entries}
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

  const layout = (
    <AppLayout
      areas={areas}
      barKeys={barKeys}
      openKey={openKey}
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
      pinsChangeable={!householdDevice}
      foldedCall={foldedInChat || covered ? undefined : foldedCall}
      playingRow={
        // An open call or conversation lies over it.
        musicPlayer && !(live && openKey === "assistant") ? (
          <PlayingRow
            playback={playback}
            player={musicPlayer}
            onOpen={onOpenPlayer}
          />
        ) : undefined
      }
    >
      {openKey === "overview" ? (
        <OverviewScreen
          notifications={notifications}
          assistantName={assistantName}
          onTalk={() => setOpenKey("assistant")}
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
            review.openReport(notification);
            // A new email opens its sheet.
            if (opensEmail(notification, personId)) {
              openEmail(notificationEmail(notification.notification_id));
            }
            // A notice about a list opens that list.
            if (notification.list_ref)
              setOpenKey(listSlotKey(notification.list_ref.list_id));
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
            onStartCall={startCall}
            unreachable={!session.signedIn}
            chatShown={assistantChat}
            onToggleChat={() => setAssistantChat((shown) => !shown)}
            entries={conversation.entries}
            onSend={emailWords.send}
            draft={emailWords.draft}
            onDraftChange={emailWords.setDraft}
            onEnd={spokenOpen ? endConversation : undefined}
            speakerChip={speakerChip}
            wakeHintShown={wakeHintShown}
          />
        )
      ) : openKey === "chat" ? (
        <ChatScreen
          assistantName={assistantName}
          {...assistantChoice}
          entries={conversation.entries}
          widthClass={widthClass}
          conversations={[]}
          unreachable={!session.signedIn}
          onSend={emailWords.send}
          about={emailWords.about}
          onDropAbout={emailWords.drop}
          draft={emailWords.draft}
          onDraftChange={emailWords.setDraft}
          notice={chatNotice}
          onCall={session.signedIn ? startCall : undefined}
          foldedCall={foldedInChat && !covered ? foldedCall : undefined}
          textSize={chatTextSize}
        />
      ) : openKey === "lists" || listIdOfSlotKey(openKey) !== undefined ? (
        <ListsArea
          key={openKey}
          bridge={bridge}
          now={now}
          widthClass={widthClass}
          openListId={listIdOfSlotKey(openKey)}
          connected={session.signedIn}
          onPin={
            householdDevice
              ? undefined
              : (listId) =>
                  setPinRequest({ key: listSlotKey(listId), at: Date.now() })
          }
        />
      ) : openKey === "timers" ? (
        <TimersArea bridge={bridge} now={now} widthClass={widthClass} />
      ) : (
        <Placeholder name={open?.label ?? openKey} />
      )}
    </AppLayout>
  );
  return (
    <QuietProvider bridge={bridge} bannerElsewhere={householdDevice}>
      <CardHost parts={cardHostParts}>
        {layout}
        {emailSheet}
        {review.sheet}
        {coveredCall}
      </CardHost>
    </QuietProvider>
  );
}

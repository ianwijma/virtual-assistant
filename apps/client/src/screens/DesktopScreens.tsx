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
  AssistantScreen,
  CallScreen,
  ChatScreen,
  callTimeLabel,
  EmailCard,
  EmailSheetLayer,
  type EnrolmentApp,
  goneNotice,
  hasUnseen,
  householdCards,
  ListsArea,
  listIdOfSlotKey,
  listSlotKey,
  notificationCards,
  OverviewScreen,
  Placeholder,
  personPhotos,
  resolveBarKeys,
  StageScreen,
  screenAreas,
  TimelineScreen,
  TimersArea,
  timelineEntriesFromNotifications,
  useCall,
  useConversation,
  useEmailWords,
  useFeedbackReview,
  useListsCopy,
  useNotifications,
  useWidthClass,
} from "@heem/screens";
import {
  type AllAreasLink,
  Avatar,
  Banner,
  Button,
  CardHost,
  type CardHostParts,
  type MediaPlayback,
  PlayingRow,
  type SideBarPerson,
  type TabArea,
  useMusicPlayer,
} from "@heem/ui";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useMemo, useRef, useState } from "react";
import { unreachableWords, useCopyCode } from "../notifications/CopyCodeButton";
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
  /** Tiles after the areas in the all-areas sheet (narrow only). */
  links?: AllAreasLink[];
  /**
   * "Record" on a card of the assistant's area: opens the settings page
   * "Your voice". Left out: the cards are not shown.
   */
  onOpenYourVoice?: () => void;
  /** Which app draws the cards. Left out: the desktop. */
  enrolmentApp?: EnrolmentApp;
  /** The one playback of the app, kept above every page. */
  playback: MediaPlayback;
  /** Called for each card that arrives. */
  onCard: (composed: ComposedCard) => void;
  /** The small playing row was touched: show that player's card in Chat. */
  onOpenPlayer: (playerId: string) => void;
  /** Another page, such as Settings, stands in front of these screens. */
  covered?: boolean;
};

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
  openUrl(address).catch(() =>
    console.warn("the page a card points at could not be opened"),
  );
}

/** The source name of a new email's notification. */
const emailSource = "email";
/** The title of a row at the least level, and of a household mailbox's. */
const leastTitle = "New email";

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
  onOpenYourVoice,
  enrolmentApp = "desktop",
  playback,
  onCard,
  onOpenPlayer,
  covered,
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
  const [savedBarKeys, changeBar] = usePinnedAreas(bridge);
  const { lists, loaded: listsLoaded } = useListsCopy(bridge);
  // A list that is gone falls back to the default of its place.
  const barKeys = useMemo(
    () =>
      listsLoaded
        ? resolveBarKeys(
            savedBarKeys,
            new Set(lists.map((entry) => entry.list_id)),
          )
        : savedBarKeys,
    [savedBarKeys, lists, listsLoaded],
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
  const widthClass = useWidthClass();

  const session = useSession(bridge);
  const assistantId = session.assistantId ?? "";
  const assistantName = session.assistantName ?? "Assistant";
  const notifications = useNotifications(bridge);
  const copyCode = useCopyCode(bridge, session.signedIn);
  // Reports are reviewed on the desktop only (decision 2044).
  const review = useFeedbackReview(bridge, enrolmentApp === "desktop");
  const conversation = useConversation(
    bridge,
    assistantId,
    session.signedIn,
    onCard,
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
  // What the cards an assistant composes can do in this app.
  const cardHostParts: CardHostParts = {
    ...drawnFromHome,
    openUrl: openPage,
    playback,
    covered,
    emailCard: (emailId) => (
      <EmailCard
        bridge={bridge}
        email={{ kind: "email", email_id: emailId }}
        copyCode={copyCode.button}
        onOpen={openEmail}
        onReply={replyTo}
      />
    ),
  };
  const emailSheet = openedEmail ? (
    <EmailSheetLayer
      bridge={bridge}
      email={openedEmail}
      copyCode={copyCode.button}
      notice={
        <>
          {copyCode.notice}
          {mailNotice ? <Banner kind="error">{mailNotice}</Banner> : null}
        </>
      }
      onReply={replyTo}
      onAsk={(email, from, subject) =>
        wordsAbout(email, "question", from, subject)
      }
      onSummarise={(email) => {
        setOpenedEmail(undefined);
        setOpenKey("chat");
        emailWords.summarise(email);
      }}
      onOpenInMail={
        // The phone keeps what it does today.
        enrolmentApp === "desktop"
          ? (messageIdHeader) => {
              setMailNotice(undefined);
              invoke("open_email_in_mail", { messageIdHeader }).catch(() =>
                setMailNotice("No mail application could be opened."),
              );
            }
          : undefined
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
  // The id of the `call.start` the server has not yet accepted or refused.
  const startId = useRef<number | undefined>(undefined);
  const call = useCall({
    onStart: () => {
      startId.current = bridge.send("call.start", { assistant: assistantId });
    },
    onMute: (muted) => bridge.send("call.mute", { muted }),
    onEnd: () => bridge.send("call.end", {}),
  });
  const resetCall = call.reset;
  // The server refused the start, or the call is gone with the session: drop
  // the local call too.
  useEffect(() => {
    const stops = [
      bridge.on("permission.denied", (_, envelope) => {
        if (envelope.re !== undefined && envelope.re === startId.current)
          resetCall();
      }),
      bridge.on("voice.closed", () => resetCall()),
      // The connection dropped: the call is lost with it.
      bridge.on("session.connect_failed", () => resetCall()),
      // A new session (after a lost connection) starts with no call.
      bridge.on("session.welcome", () => resetCall()),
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
    call.callOn && openKey === "assistant" && widthClass !== "narrow"
      ? call.chatShown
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
    />
  );
  const callState: "listening" | "speaking" | "thinking" | "muted" = call.muted
    ? "muted"
    : conversation.deviceState === "speaking"
      ? "speaking"
      : conversation.deviceState === "thinking"
        ? "thinking"
        : "listening";
  const time = call.startedAt ? callTimeLabel(now - call.startedAt) : undefined;
  const startCall = () => {
    if (assistantId === "" || !session.signedIn) return;
    call.startCall();
    setOpenKey("assistant");
  };
  const callProps = {
    assistantName,
    figure,
    state: callState,
    time,
    person: callPerson,
    muted: call.muted,
    onMute: call.toggleMute,
    onEnd: call.endCall,
    captionsOn,
    onToggleCaptions: () => setCaptionsOn((on) => !on),
  } as const;
  const foldedCall = call.callOn
    ? {
        face: <div className="size-11 rounded-full bg-accent-soft" />,
        name: assistantName,
        state: callState,
        onUnfold: () => setOpenKey("assistant"),
        onMute: call.toggleMute,
        onEnd: call.endCall,
      }
    : undefined;

  const open = screenAreas.find((area) => area.key === openKey);
  const stageOn =
    call.callOn && openKey === "assistant" && widthClass !== "narrow";

  const onOpen = (key: string) => {
    if (key === "settings" && onOpenSettings) {
      onOpenSettings();
      return;
    }
    setOpenKey(key);
  };

  if (stageOn) {
    return (
      <CardHost parts={cardHostParts}>
        <StageScreen
          {...callProps}
          onChat={call.toggleChat}
          chatShown={call.chatShown}
          entries={conversation.entries}
          onSend={conversation.sendTyped}
        />
        {emailSheet}
      </CardHost>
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
      dotKeys={hasUnseen(notifications, personId) ? ["overview"] : []}
      person={sidePerson}
      playingRow={
        // An open call lies over it.
        musicPlayer && !(call.callOn && openKey === "assistant") ? (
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
          onAcknowledge={(id) => sendActed(bridge, id, acknowledgeAction)}
          onSnooze={(id) => sendActed(bridge, id, snoozeAction)}
          onSettle={(id) => sendActed(bridge, id, settleAction)}
          onMoveTo={(id, section) => sendActed(bridge, id, moveAction(section))}
          rowButtons={(notification) => {
            const reviewButton = review.reviewButton(notification);
            if (reviewButton) return reviewButton;
            const code = copyCode.rowButtons(notification);
            if (
              notification.source_name !== emailSource ||
              notification.title === "" ||
              notification.title === leastTitle
            ) {
              return code;
            }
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
            if (
              notification.source_name === emailSource &&
              notification.title !== ""
            ) {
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
        call.callOn && widthClass === "narrow" ? (
          <CallScreen {...callProps} onChat={() => setOpenKey("chat")} />
        ) : (
          <AssistantScreen
            assistantName={assistantName}
            assistantId={assistantId}
            avatar={avatar}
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
            onSend={conversation.sendTyped}
          />
        )
      ) : openKey === "chat" ? (
        <ChatScreen
          assistantName={assistantName}
          assistantId={assistantId}
          entries={conversation.entries}
          widthClass={widthClass}
          conversations={[]}
          onSend={emailWords.send}
          about={emailWords.about}
          onDropAbout={emailWords.drop}
          draft={emailWords.draft}
          onDraftChange={emailWords.setDraft}
          notice={chatNotice}
          onCall={session.signedIn ? startCall : undefined}
          foldedCall={foldedCall}
        />
      ) : openKey === "lists" || listIdOfSlotKey(openKey) !== undefined ? (
        <ListsArea
          key={openKey}
          bridge={bridge}
          now={now}
          widthClass={widthClass}
          openListId={listIdOfSlotKey(openKey)}
          connected={session.signedIn}
          onPin={(listId) =>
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
    <CardHost parts={cardHostParts}>
      {layout}
      {emailSheet}
      {review.sheet}
    </CardHost>
  );
}

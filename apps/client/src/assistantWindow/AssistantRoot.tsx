import type { EmailReference } from "@heem/bridge";
import {
  callTimeLabel,
  EmailAboutRow,
  EmailCard,
  EmailSheetLayer,
  householdCards,
  notificationCards,
  type OpenedEmailActions,
  personPhotos,
  QuietProvider,
  useCallCaptions,
  useConversation,
  useEmailWords,
} from "@heem/screens";
import { Banner, type CallState, CardHost, type CardHostParts } from "@heem/ui";
import { invoke } from "@tauri-apps/api/core";
import {
  type RefObject,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useShownAccent } from "../accent/useShownAccent";
import { openBridge } from "../bridge";
import { watchAssignedAssistant } from "../chat/conversation";
import { createSeenCards } from "../chat/seenCards";
import { useAdvancedHistory } from "../chat/useAdvancedHistory";
import { useCardLargeSeconds } from "../chat/useCardLargeSeconds";
import { windowPeer } from "../chat/windowPeer";
import { wireSettings } from "../launcher/settingsWiring";
import { useWindowPlayback } from "../media/useWindowPlayback";
import { createNotificationHub } from "../notificationHub";
import { useCopyCode } from "../notifications/CopyCodeButton";
import { AssistantFigure } from "../screens/AssistantFigure";
import { useSession, watchSession } from "../screens/useSession";
import { useShownAssistant } from "../screens/useShownAssistant";
import { useTalking } from "../screens/useTalking";
import { useMicrophoneMute, useTalkKeyOn } from "../settings";
import { AssistantWindowView } from "./AssistantWindowView";
import {
  afterClosing,
  arrangeWindow,
  endConversation,
  fakeAssistantWindowApi,
  firstAssistantWindowSettings,
  hideWindow,
  type OpenRequest,
  onCloseRequest,
  onOpenRequest,
  showWindow,
  tauriAssistantWindowApi,
  type WindowSize,
} from "./assistantWindow";
import { useKeptWindowSettings } from "./useAssistantWindowSettings";
import { usePersonGone } from "./usePersonGone";

const inTauri = "__TAURI_INTERNALS__" in window;

/** How long a conversation that was asked for waits for home. */
const startWaitMs = 15_000;

// The page has a bridge of its own, as the launcher has.
function wire() {
  const own = openBridge();
  watchAssignedAssistant(own);
  // The page lives as long as the app, and only its cards need notifications.
  const { bridge } = createNotificationHub(own, { newestOnly: true });
  watchSession(bridge);
  const { deviceOwner, listeningApi } = wireSettings(bridge, inTauri);
  const windowApi =
    inTauri || !import.meta.env.DEV
      ? tauriAssistantWindowApi()
      : fakeAssistantWindowApi();
  const peer = inTauri ? windowPeer("owner") : undefined;
  return { bridge, deviceOwner, listeningApi, windowApi, peer };
}
type Wiring = ReturnType<typeof wire>;

// A page a card points at. The address may be private, so a failure is told
// without it.
function openPage(address: string) {
  invoke("open_page", { url: address }).catch(() =>
    console.warn("the page a card points at could not be opened"),
  );
}

/** What the desktop asks of the window. */
type WindowRequests = {
  open: (request: OpenRequest) => void;
  close: () => void;
};

/**
 * The page of the assistant's own window. It lives as long as the app, also
 * while the window is hidden, and owns the conversation: that goes on while the
 * size changes. What it holds is of one person: when that person is gone, the
 * window hides and all of it is dropped.
 */
export function AssistantRoot() {
  const [wiring] = useState(wire);
  const { bridge, deviceOwner } = wiring;
  useShownAccent(bridge, deviceOwner, false);
  useEffect(() => {
    // The window shows only its rounded panel: nothing paints behind it.
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  }, []);

  const [peopleBefore, setPeopleBefore] = useState(0);
  const personGone = useCallback(() => {
    // Out of sight first: then nothing is left to show.
    if (inTauri) hideWindow();
    if (inTauri) endConversation().catch(() => {});
    setPeopleBefore((count) => count + 1);
  }, []);
  usePersonGone(bridge, personGone);

  const requests = useRef<WindowRequests>(null);
  useEffect(() => {
    if (!inTauri) return;
    const stops = [
      onOpenRequest((request) => requests.current?.open(request)),
      onCloseRequest(() => requests.current?.close()),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, []);

  return (
    <PersonsAssistant
      key={peopleBefore}
      wiring={wiring}
      requests={requests}
      // In a browser there is no window to open.
      startSize={inTauri || peopleBefore > 0 ? undefined : "small"}
    />
  );
}

/** The assistant's window for one person. */
function PersonsAssistant({
  wiring: { bridge, listeningApi, windowApi, peer },
  requests,
  startSize,
}: {
  wiring: Wiring;
  requests: RefObject<WindowRequests | null>;
  startSize: WindowSize | undefined;
}) {
  const session = useSession(bridge);
  const shown = useShownAssistant(bridge);
  const kept = useKeptWindowSettings(windowApi) ?? firstAssistantWindowSettings;
  const microphoneMute = useMicrophoneMute(listeningApi);
  const talkKeyOn = useTalkKeyOn(listeningApi);
  // An app without a voice has no command for it: then the server is told.
  const endOwned = useCallback(
    () => endConversation().catch(() => void bridge.send("call.end", {})),
    [bridge],
  );
  const talk = useTalking(bridge, {
    shown,
    signedIn: session.signedIn,
    microphoneMute,
    owner: { talkKeyOn, end: endOwned },
  });
  const { assistantId, assistantName, talking } = talk;

  const { playback, onCard } = useWindowPlayback(bridge, "assistant");
  const [seenCards] = useState(createSeenCards);
  const conversation = useConversation(
    bridge,
    assistantId,
    session.signedIn,
    onCard,
    {
      advanced: useAdvancedHistory(bridge, session.personId),
      largeSeconds: useCardLargeSeconds(bridge),
      onCardSeen: seenCards.tell,
      peer,
    },
  );
  const emailWords = useEmailWords(bridge, assistantId, conversation.sendTyped);
  const copyCode = useCopyCode(bridge, session.signedIn);
  const caption = useCallCaptions(bridge);

  // Undefined: the window is closed.
  const [size, setSize] = useState<WindowSize | undefined>(startSize);
  /** The bar shows by itself: it goes when the conversation is over. */
  const barByItself = useRef(false);
  const show = (next: WindowSize, asked: boolean) => {
    barByItself.current = !asked;
    setSize(next);
    if (!inTauri) return;
    showWindow(next, asked).then((shows) => {
      // The computer is locked: it is closed.
      if (!shows) setSize(undefined);
    });
  };
  const hide = () => {
    barByItself.current = false;
    startAskedAt.current = undefined;
    setSize(undefined);
    if (inTauri) hideWindow();
  };
  const close = async () => {
    const after = afterClosing(size ?? "small", talking, kept.closing);
    // The listening is over before its End is out of sight.
    if (after.ends) await talk.end();
    if (after.shows) show(after.shows, false);
    else hide();
  };
  useEffect(() => {
    if (talking || !barByItself.current) return;
    barByItself.current = false;
    setSize(undefined);
    if (inTauri) hideWindow();
  }, [talking]);
  // The bar is longer with words: it takes its new size at once.
  const { wordsInBar, barOnTop, smallOnTop, largeOnTop } = kept;
  const shownSize = useRef(size);
  shownSize.current = size;
  useEffect(() => {
    if (inTauri && shownSize.current) arrangeWindow(shownSize.current);
  }, [wordsInBar, barOnTop, smallOnTop, largeOnTop]);

  // A conversation that was asked for before home or the assistant was there
  // starts once both are, unless that takes long.
  const startAskedAt = useRef<number>(undefined);
  const { canStart, start } = talk;
  const startNow = useRef(start);
  startNow.current = start;
  useEffect(() => {
    const askedAt = startAskedAt.current;
    if (!canStart || askedAt === undefined) return;
    startAskedAt.current = undefined;
    if (Date.now() - askedAt < startWaitMs) startNow.current();
  }, [canStart]);
  requests.current = {
    open: (request) => {
      show(request.size, true);
      if (request.start && !start()) startAskedAt.current = Date.now();
    },
    close: () => void close(),
  };

  const [now, setNow] = useState(Date.now());
  const { startedAt } = talk.call;
  useEffect(() => {
    if (startedAt === undefined) return;
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [startedAt]);

  const { deviceState } = conversation;
  const state: CallState = talk.muted
    ? "muted"
    : deviceState === "speaking" || deviceState === "thinking"
      ? deviceState
      : talk.live || talk.heard
        ? "listening"
        : "ready";

  // The email whose sheet is open.
  const [openedEmail, setOpenedEmail] = useState<EmailReference>();
  const [mailNotice, setMailNotice] = useState<string>();
  const emailActions: OpenedEmailActions = {
    copyCode: copyCode.button,
    onReply: (email, from, subject) => {
      setOpenedEmail(undefined);
      emailWords.start({ about: { email, purpose: "reply" }, from, subject });
    },
    onAsk: (email, from, subject) => {
      setOpenedEmail(undefined);
      emailWords.start({
        about: { email, purpose: "question" },
        from,
        subject,
      });
    },
    onSummarise: (email) => {
      setOpenedEmail(undefined);
      emailWords.summarise(email);
    },
    onOpenInMail: (messageIdHeader) => {
      setMailNotice(undefined);
      invoke("open_email_in_mail", { messageIdHeader }).catch(() =>
        setMailNotice("No mail application could be opened."),
      );
    },
  };
  const notice = (
    <>
      {copyCode.notice}
      {mailNotice ? <Banner kind="error">{mailNotice}</Banner> : null}
      {emailWords.notice ? (
        <Banner kind="error">{emailWords.notice}</Banner>
      ) : null}
    </>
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
  const cardHostParts: CardHostParts = {
    ...drawnFromHome,
    openUrl: openPage,
    playback,
    covered: size !== "large",
    emailCard: (emailId, large) => (
      <EmailCard
        {...emailActions}
        bridge={bridge}
        email={{ kind: "email", email_id: emailId }}
        large={large}
        notice={openedEmail ? undefined : notice}
        onOpen={(email) => {
          setMailNotice(undefined);
          setOpenedEmail(email);
        }}
      />
    ),
  };

  const newestReply = [...conversation.entries]
    .reverse()
    .find((entry) => entry.kind === "message" && entry.side === "assistant");
  const shownReply =
    size === "large" &&
    newestReply?.kind === "message" &&
    typeof newestReply.text === "string"
      ? { id: newestReply.id, chars: [...newestReply.text].length }
      : undefined;

  // Nothing is drawn while the window is closed; the conversation goes on.
  if (size === undefined) return null;
  return (
    <div className="compact text-text">
      <QuietProvider bridge={bridge}>
        <CardHost parts={cardHostParts}>
          <AssistantWindowView
            size={size}
            assistantName={assistantName}
            // To talk to another one a person ends the conversation first.
            assistants={talking ? [] : shown.assistants}
            assistantId={assistantId}
            onChooseAssistant={shown.pick}
            figure={
              <AssistantFigure
                bridge={bridge}
                assistantId={assistantId}
                shownReply={shownReply}
                seenCards={seenCards}
                wholeHeight={
                  size === "large" ? "var(--figure-height)" : "216px"
                }
              />
            }
            face={
              <AssistantFigure
                bridge={bridge}
                assistantId={assistantId}
                faceSize={48}
                seenCards={seenCards}
              />
            }
            state={state}
            time={startedAt ? callTimeLabel(now - startedAt) : undefined}
            words={wordsInBar ? caption?.now : undefined}
            unreachable={!session.signedIn}
            noAssistant={assistantId === ""}
            talking={talking}
            muted={talk.muted}
            onStart={talk.start}
            onMute={talk.toggleMute}
            onEnd={() => void talk.end()}
            onSize={(next) => show(next, true)}
            onClose={() => void close()}
            belowFigure={notice}
            conversation={{ entries: conversation.entries }}
            aboutRow={
              emailWords.about ? (
                <EmailAboutRow
                  about={emailWords.about}
                  onDrop={emailWords.drop}
                />
              ) : undefined
            }
            chatBar={{
              value: emailWords.draft,
              onValueChange: emailWords.setDraft,
              onSend: emailWords.send,
              placeholder: `Message ${assistantName}`,
            }}
          />
          {openedEmail && size === "large" ? (
            <EmailSheetLayer
              {...emailActions}
              bridge={bridge}
              email={openedEmail}
              notice={notice}
              onClose={() => setOpenedEmail(undefined)}
            />
          ) : null}
        </CardHost>
      </QuietProvider>
    </div>
  );
}

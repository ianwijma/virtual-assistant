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
import {
  Banner,
  CardHost,
  type CardHostParts,
  leaveSheets,
  sheetsHoldInput,
} from "@heem/ui";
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
import { wireDevice } from "../launcher/deviceWiring";
import { openPanelPageHere } from "../launcher/openPanelPage";
import { useWindowPlayback } from "../media/useWindowPlayback";
import { createNotificationHub } from "../notificationHub";
import { useCopyCode } from "../notifications/CopyCodeButton";
import { AssistantFigure } from "../screens/AssistantFigure";
import { watchVoiceState } from "../screens/lastVoiceState";
import { stateOfTalking } from "../screens/stateOfTalking";
import { signInOf, useSession, watchSession } from "../screens/useSession";
import { useShownAssistant } from "../screens/useShownAssistant";
import { useTalking } from "../screens/useTalking";
import { useListeningNow, useMicrophoneMute } from "../settings";
import { AssistantWindowView } from "./AssistantWindowView";
import {
  afterClosing,
  arrangeWindow,
  endConversation,
  hideWindow,
  type OpenRequest,
  onCloseRequest,
  onOpenRequest,
  showWindow,
  tauriAssistantWindowApi,
  type WindowSize,
} from "./assistantWindow";
import {
  fakeAssistantWindowApi,
  firstAssistantWindowSettings,
} from "./assistantWindowSettings";
import { useKeptWindowSettings } from "./useAssistantWindowSettings";
import { usePersonGone } from "./usePersonGone";

const inTauri = "__TAURI_INTERNALS__" in window;

/** How long after the click a conversation may still start. */
const startWaitMs = 15_000;

// The page has a bridge of its own, as the launcher has.
function wire() {
  const own = openBridge();
  watchAssignedAssistant(own);
  // The page lives as long as the app, and only its cards need notifications.
  const { bridge } = createNotificationHub(own, {
    newestOnly: true,
    appSendsReceipts: inTauri,
  });
  watchSession(bridge);
  watchVoiceState(bridge);
  const { deviceOwner, listeningApi } = wireDevice(bridge, inTauri);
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

/** How long the bar that came by itself stays when a conversation is over. */
const signStaysMs = 700;

/** What the desktop asks of the window. */
type WindowRequests = {
  open: (request: OpenRequest) => void;
  close: (by: "page" | "desktop") => void;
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
      onCloseRequest((by) => requests.current?.close(by)),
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
  const listeningNow = useListeningNow(listeningApi);
  // An app without a voice has no command for it: then the server is told.
  const endOwned = useCallback(
    () => endConversation().catch(() => void bridge.send("call.end", {})),
    [bridge],
  );
  const talk = useTalking(bridge, {
    shown,
    signedIn: session.signedIn,
    microphoneMute,
    owner: { talkKeyOn: listeningNow.talkKeyOn, end: endOwned },
  });
  const { assistantId, assistantName, talking } = talk;

  const { playback, onCard } = useWindowPlayback(bridge, "assistant");
  const [seenCards] = useState(createSeenCards);
  const openPanelPage = useCallback(
    (page: string) => openPanelPageHere(bridge, page),
    [bridge],
  );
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
      signIn: signInOf(session),
      onOpenPanelPage: openPanelPage,
    },
  );
  const emailWords = useEmailWords(bridge, assistantId, conversation.sendTyped);
  const copyCode = useCopyCode(bridge, session.signedIn);
  const caption = useCallCaptions(bridge);

  // Another application records: the computer hears nothing, though the server
  // still waits for more.
  const isDeaf =
    conversation.deviceState === "follow_up" &&
    (listeningNow.pausedBy !== null || !listeningNow.recordersKnown);
  /** The assistant hears the person, or works on what it heard. */
  const signIsOn = talk.live || (talk.heard && !isDeaf);

  // Undefined: the window is closed.
  const [size, setSize] = useState<WindowSize | undefined>(startSize);
  /** The bar shows by itself: it goes when the conversation is over. */
  const barByItself = useRef(false);
  /** The person closed the window during this conversation, and wants no bar. */
  const closedMeanwhile = useRef(false);
  const [conversationsOver, setConversationsOver] = useState(0);
  /** Counts what the window was told to do: only the newest counts. */
  const changes = useRef(0);
  /** The window is on the screen, as far as the desktop said. */
  const isOnScreen = useRef(!inTauri);
  /** When the person asked for a conversation that did not start yet. */
  const startAskedAt = useRef<number>(undefined);
  const { canStart, start } = talk;
  const startNow = useRef(start);
  startNow.current = start;
  // It starts once the window shows, home is there and there is an assistant,
  // unless that takes long.
  const startIfWanted = useCallback(() => {
    const askedAt = startAskedAt.current;
    if (askedAt === undefined || !isOnScreen.current) return;
    const isLate = Date.now() - askedAt >= startWaitMs;
    if (isLate || startNow.current()) startAskedAt.current = undefined;
  }, []);
  useEffect(() => {
    if (canStart) startIfWanted();
  }, [canStart, startIfWanted]);
  useEffect(
    () => () => {
      // This person is gone: a window that comes now starts nothing.
      changes.current += 1;
      startAskedAt.current = undefined;
    },
    [],
  );

  const show = (next: WindowSize, asked: boolean) => {
    changes.current += 1;
    const change = changes.current;
    barByItself.current = !asked;
    setSize(next);
    if (!inTauri) return startIfWanted();
    isOnScreen.current = false;
    showWindow(next, asked).then((shows) => {
      if (change !== changes.current) return;
      isOnScreen.current = shows;
      if (shows) return startIfWanted();
      // The computer is locked: it is closed.
      startAskedAt.current = undefined;
      setSize(undefined);
    });
  };
  const hide = () => {
    changes.current += 1;
    barByItself.current = false;
    startAskedAt.current = undefined;
    setSize(undefined);
    if (!inTauri) return;
    isOnScreen.current = false;
    hideWindow();
  };
  const end = () => {
    startAskedAt.current = undefined;
    return talk.end();
  };
  /** The listening is over before its End is out of sight. */
  const endAndHide = async () => {
    const change = changes.current;
    closedMeanwhile.current = talking;
    await end();
    // Not when the person opened it again meanwhile.
    if (change === changes.current) hide();
  };
  const close = () => {
    // What was asked for and did not start is not wanted any more.
    startAskedAt.current = undefined;
    const after = afterClosing(size ?? "small", talking, kept.closing);
    closedMeanwhile.current = signIsOn && !after.shows;
    if (after.ends) void endAndHide();
    // Nothing would take a bar away that comes when nobody listens any more.
    else if (after.shows && signIsOn) show(after.shows, false);
    else hide();
  };
  // What a person does to the window waits while a sheet asks about words that
  // are not saved. By the time of the answer the conversation may be another.
  const ways = useRef({ close, show });
  ways.current = { close, show };
  const askToClose = () => leaveSheets(() => ways.current.close());
  const askToShow = (next: WindowSize) => {
    // The question has to be in sight.
    if (size !== undefined && next !== size && sheetsHoldInput())
      show(size, true);
    leaveSheets(() => ways.current.show(next, true));
  };
  // While the window is closed the bar is the sign that the assistant hears
  // the person. It goes once the assistant stops listening, and not in the
  // short pause before a follow-up.
  const sign = useRef({ show: () => {}, hide: () => {} });
  sign.current = {
    show: () => {
      if (size === undefined && !closedMeanwhile.current) show("bar", false);
    },
    hide: () => {
      closedMeanwhile.current = false;
      if (barByItself.current) hide();
    },
  };
  useEffect(() => {
    if (signIsOn) {
      sign.current.show();
      return;
    }
    const timer = window.setTimeout(() => sign.current.hide(), signStaysMs);
    return () => window.clearTimeout(timer);
  }, [signIsOn, conversationsOver]);
  // Closing the window counts until that conversation is over. The next one may
  // begin at once.
  const callNow = useRef({ live: talk.live, id: talk.buttonCall });
  callNow.current = { live: talk.live, id: talk.buttonCall };
  useEffect(
    () =>
      bridge.on("voice.closed", (_, { re }) => {
        const { live, id } = callNow.current;
        // A typed question that ends in a call leaves the call on.
        if (live && (re === undefined || re !== id)) return;
        closedMeanwhile.current = false;
        setConversationsOver((count) => count + 1);
      }),
    [bridge],
  );
  // The bar is longer with words: it takes its new size at once.
  const { wordsInBar, barOnTop, smallOnTop, largeOnTop } = kept;
  const shownSize = useRef(size);
  shownSize.current = size;
  useEffect(() => {
    if (inTauri && shownSize.current) arrangeWindow(shownSize.current);
  }, [wordsInBar, barOnTop, smallOnTop, largeOnTop]);

  requests.current = {
    open: ({ size: asked, startAskedAt: startAsked }) => {
      if (startAsked !== null) startAskedAt.current = startAsked;
      // In the size it has, the sheets stay as they are.
      if (asked === size) show(asked, true);
      else askToShow(asked);
    },
    // The request is taken before this is called, so a question has all the
    // time it needs. "desktop": it is closed already, and this page follows.
    close: (by) => (by === "page" ? askToClose() : void endAndHide()),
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
  const state = stateOfTalking(
    deviceState,
    { muted: talk.muted, listens: signIsOn },
    listeningNow,
  );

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
            onEnd={() => void end()}
            onSize={askToShow}
            onClose={askToClose}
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

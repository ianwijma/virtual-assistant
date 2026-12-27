import type { EmailReference } from "@heem/bridge";
import {
  callTimeLabel,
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
import { useEffect, useMemo, useRef, useState } from "react";
import { useShownAccent } from "../accent/useShownAccent";
import { openBridge } from "../bridge";
import { watchAssignedAssistant } from "../chat/conversation";
import { createSeenCards } from "../chat/seenCards";
import { useAdvancedHistory } from "../chat/useAdvancedHistory";
import { useCardLargeSeconds } from "../chat/useCardLargeSeconds";
import { wireSettings } from "../launcher/settingsWiring";
import { useWindowPlayback } from "../media/useWindowPlayback";
import { createNotificationHub } from "../notificationHub";
import { useCopyCode } from "../notifications/CopyCodeButton";
import { AssistantFigure } from "../screens/AssistantFigure";
import { useSession, watchSession } from "../screens/useSession";
import { useShownAssistant } from "../screens/useShownAssistant";
import { useTalking } from "../screens/useTalking";
import { useMicrophoneMute } from "../settings";
import { AssistantWindowView } from "./AssistantWindowView";
import {
  afterClosing,
  arrangeWindow,
  fakeAssistantWindowApi,
  firstAssistantWindowSettings,
  hideWindow,
  onCloseRequest,
  onOpenRequest,
  showWindow,
  tauriAssistantWindowApi,
  type WindowSize,
} from "./assistantWindow";
import { useKeptWindowSettings } from "./useAssistantWindowSettings";

const inTauri = "__TAURI_INTERNALS__" in window;

// The page has a bridge of its own, as the launcher has.
function wire() {
  const own = openBridge();
  watchAssignedAssistant(own);
  const { bridge } = createNotificationHub(own);
  watchSession(bridge);
  const { deviceOwner, listeningApi } = wireSettings(bridge, inTauri);
  const windowApi =
    inTauri || !import.meta.env.DEV
      ? tauriAssistantWindowApi()
      : fakeAssistantWindowApi();
  return { bridge, deviceOwner, listeningApi, windowApi };
}

// A page a card points at. The address may be private, so a failure is told
// without it.
function openPage(address: string) {
  invoke("open_page", { url: address }).catch(() =>
    console.warn("the page a card points at could not be opened"),
  );
}

/**
 * The page of the assistant's own window. It lives as long as the app, also
 * while the window is hidden, and has the conversation: that goes on while the
 * size changes.
 */
export function AssistantRoot() {
  const [{ bridge, deviceOwner, listeningApi, windowApi }] = useState(wire);
  useShownAccent(bridge, deviceOwner, false);
  const session = useSession(bridge);
  const shown = useShownAssistant(bridge);
  const kept = useKeptWindowSettings(windowApi) ?? firstAssistantWindowSettings;
  const microphoneMute = useMicrophoneMute(listeningApi);
  const talk = useTalking(bridge, {
    shown,
    signedIn: session.signedIn,
    microphoneMute,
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
    },
  );
  const emailWords = useEmailWords(bridge, assistantId, conversation.sendTyped);
  const copyCode = useCopyCode(bridge, session.signedIn);
  const caption = useCallCaptions(bridge);

  useEffect(() => {
    // The window shows only its rounded panel: nothing paints behind it.
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  }, []);

  // Undefined: the window is closed.
  const [size, setSize] = useState<WindowSize | undefined>(
    inTauri ? undefined : "small",
  );
  /** The bar shows by itself: it goes when the conversation is over. */
  const barByItself = useRef(false);
  const show = (next: WindowSize, asked: boolean) => {
    barByItself.current = !asked;
    setSize(next);
    showWindow(next, asked);
  };
  const hide = () => {
    setSize(undefined);
    hideWindow();
  };
  const close = () => {
    const after = afterClosing(size ?? "small", talking, kept.closing);
    if (after.ends) talk.end();
    if (after.shows) show(after.shows, false);
    else hide();
  };
  useEffect(() => {
    if (talking || !barByItself.current) return;
    barByItself.current = false;
    setSize(undefined);
    hideWindow();
  }, [talking]);
  // The bar is longer with words: it takes its new size at once.
  const { wordsInBar, barOnTop, smallOnTop, largeOnTop } = kept;
  const shownSize = useRef(size);
  shownSize.current = size;
  useEffect(() => {
    if (inTauri && shownSize.current) arrangeWindow(shownSize.current);
  }, [wordsInBar, barOnTop, smallOnTop, largeOnTop]);

  // The newest of each, for the listeners below.
  const latest = useRef({ show, close, start: talk.start });
  latest.current = { show, close, start: talk.start };
  useEffect(() => {
    if (!inTauri) return;
    const stops = [
      onOpenRequest((request) => {
        latest.current.show(request.size, true);
        if (request.start) latest.current.start();
      }),
      onCloseRequest(() => latest.current.close()),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, []);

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
      : talk.live || (talking && deviceState !== "idle")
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
            talking={talking}
            muted={talk.muted}
            onStart={talk.start}
            onMute={talk.toggleMute}
            onEnd={talk.end}
            onSize={(next) => show(next, true)}
            onClose={close}
            belowFigure={notice}
            conversation={{ entries: conversation.entries }}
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

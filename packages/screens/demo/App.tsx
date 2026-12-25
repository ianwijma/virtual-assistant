import { Bell, HeemIconProvider } from "@heem/assets/icons";
import { createMockBridge } from "@heem/bridge/mock";
import { Avatar, SideBar } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import {
  AppLayout,
  AssistantScreen,
  CallScreen,
  ChatScreen,
  callTimeLabel,
  defaultBarKeys,
  hasUnseen,
  OverviewScreen,
  Placeholder,
  StageScreen,
  screenAreas,
  type TimelineEntry,
  TimelineScreen,
  timelineEntriesFromNotifications,
  useCall,
  useConversation,
  useNotifications,
  useWidthClass,
} from "../src";
import {
  demoPersonId,
  demoStart,
  sampleConversations,
  sampleSteps,
} from "./sample";

const assistantName = "Juno";
const assistants = [
  { assistantId: "juno", name: "Juno" },
  { assistantId: "milo", name: "Milo" },
];
const person = { name: "Ian", initial: "I", accent: "tide" } as const;
const hour = 60 * 60 * 1000;

// The demo has no figure art: a soft shape stands in for it.
const figure = (
  <div
    className="rounded-full bg-accent-soft"
    style={{ height: "min(40dvh, 320px)", aspectRatio: "1" }}
  />
);
const face = <div className="size-[44px] rounded-full bg-accent-soft" />;

// Two things that are coming, for the Timeline's upper half.
const comingEntries: TimelineEntry[] = [
  {
    entryId: "coming-bins",
    at: demoStart + 3 * hour,
    title: "Bins go out tonight",
    text: "Reminder",
    icon: Bell,
  },
  {
    entryId: "coming-tomorrow",
    at: demoStart + 20 * hour,
    title: "Call Mia back",
    text: "Reminder",
    icon: Bell,
  },
];

/** `?area=timeline` picks the open area, `?all=1` opens the sheet, `?scheme=dark`. */
export function App() {
  const params = new URLSearchParams(window.location.search);
  const [openKey, setOpenKey] = useState(params.get("area") ?? "overview");
  const [barKeys, setBarKeys] = useState(defaultBarKeys);
  const [now, setNow] = useState(Date.now());
  const widthClass = useWidthClass();
  const bridge = useMemo(() => createMockBridge({ steps: sampleSteps }), []);
  const notifications = useNotifications(bridge);
  const conversation = useConversation(bridge, "juno");
  const call = useCall();
  const [assistantChat, setAssistantChat] = useState(false);
  const [captionsOn, setCaptionsOn] = useState(false);
  // Picking an area from the stage folds the call: it keeps running.
  const [callFolded, setCallFolded] = useState(false);
  const startCall = () => {
    setCallFolded(false);
    call.startCall();
  };
  useEffect(() => {
    bridge.play();
    return () => bridge.close();
  }, [bridge]);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);
  const entries = useMemo(
    () => [
      ...timelineEntriesFromNotifications(notifications),
      ...comingEntries,
    ],
    [notifications],
  );
  const open = screenAreas.find((area) => area.key === openKey);

  // The call: start, mute and end are local here, the protocol has no call
  // messages yet (open question 29).
  const callState: "listening" | "speaking" | "thinking" | "muted" = call.muted
    ? "muted"
    : conversation.deviceState === "speaking"
      ? "speaking"
      : conversation.deviceState === "thinking"
        ? "thinking"
        : "listening";
  const time = call.startedAt ? callTimeLabel(now - call.startedAt) : undefined;
  const foldedCall = call.callOn
    ? {
        face,
        name: assistantName,
        state: callState,
        onUnfold: () => {
          setCallFolded(false);
          setOpenKey("assistant");
        },
        onMute: call.toggleMute,
        onEnd: call.endCall,
      }
    : undefined;
  const sideBar = (
    <SideBar
      className="h-full"
      selectedId={openKey}
      person={person}
      groups={[
        {
          id: "all",
          label: "All areas",
          entries: screenAreas.map((area) => ({
            id: area.key,
            label: area.label,
            icon: area.icon,
          })),
        },
      ]}
      onSelect={(key) => {
        setCallFolded(key !== "assistant");
        setOpenKey(key);
      }}
    />
  );
  const callProps = {
    assistantName,
    figure,
    state: callState,
    time,
    person,
    muted: call.muted,
    onMute: call.toggleMute,
    onEnd: call.endCall,
    captionsOn,
    onToggleCaptions: () => setCaptionsOn((on) => !on),
  } as const;
  const stageOn = call.callOn && !callFolded && widthClass !== "narrow";

  return (
    <div
      className={`${params.get("scheme") === "dark" ? "dark" : "light"} accent-tide bg-bg text-text`}
    >
      <HeemIconProvider small>
        {stageOn ? (
          <StageScreen
            {...callProps}
            onChat={call.toggleChat}
            chatShown={call.chatShown}
            entries={conversation.entries}
            onSend={conversation.sendTyped}
            sideBar={() => sideBar}
          />
        ) : (
          <AppLayout
            areas={screenAreas}
            barKeys={barKeys}
            openKey={openKey}
            onOpen={setOpenKey}
            onBarChange={setBarKeys}
            widthClass={widthClass}
            // ?all=1 is for screenshots: the sheet opens by itself.
            startWithSheetOpen={params.get("all") === "1"}
            dotKeys={hasUnseen(notifications, demoPersonId) ? ["overview"] : []}
            person={person}
          >
            {openKey === "overview" ? (
              <OverviewScreen
                notifications={notifications}
                assistantName={assistantName}
                onTalk={() => setOpenKey("assistant")}
                widthClass={widthClass}
                personId={demoPersonId}
                now={now}
              />
            ) : openKey === "timeline" ? (
              <TimelineScreen
                entries={entries}
                widthClass={widthClass}
                now={now}
              />
            ) : openKey === "assistant" ? (
              call.callOn && widthClass === "narrow" ? (
                <CallScreen {...callProps} onChat={() => setOpenKey("chat")} />
              ) : (
                <AssistantScreen
                  assistantName={assistantName}
                  assistants={assistants}
                  assistantId="juno"
                  avatar={<Avatar size={32}>I</Avatar>}
                  figure={figure}
                  widthClass={widthClass}
                  onStartCall={startCall}
                  chatShown={assistantChat}
                  onToggleChat={() => setAssistantChat((shown) => !shown)}
                  entries={conversation.entries}
                  onSend={conversation.sendTyped}
                />
              )
            ) : openKey === "chat" ? (
              <ChatScreen
                assistantName={assistantName}
                assistants={assistants}
                assistantId="juno"
                entries={conversation.entries}
                widthClass={widthClass}
                conversations={sampleConversations}
                openConversationId="c4"
                onSend={conversation.sendTyped}
                onCall={() => {
                  startCall();
                  setOpenKey("assistant");
                }}
                foldedCall={foldedCall}
              />
            ) : (
              <Placeholder name={open?.label ?? openKey} />
            )}
          </AppLayout>
        )}
      </HeemIconProvider>
    </div>
  );
}

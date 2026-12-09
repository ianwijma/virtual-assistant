import { Bell, HeemIconProvider } from "@heem/assets/icons";
import { createMockBridge } from "@heem/bridge/mock";
import { useEffect, useMemo, useState } from "react";
import {
  AppLayout,
  defaultBarKeys,
  hasUnseen,
  OverviewScreen,
  Placeholder,
  screenAreas,
  type TimelineEntry,
  TimelineScreen,
  timelineEntriesFromNotifications,
  useNotifications,
  useWidthClass,
} from "../src";
import { demoPersonId, demoStart, sampleSteps } from "./sample";

const assistantName = "Juno";
const hour = 60 * 60 * 1000;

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
  useEffect(() => {
    bridge.play();
    return () => bridge.close();
  }, [bridge]);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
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
  return (
    <div
      className={`${params.get("scheme") === "dark" ? "dark" : "light"} accent-tide bg-bg text-text`}
    >
      <HeemIconProvider small>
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
          person={{ name: "Ian", initial: "I", accent: "tide" }}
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
          ) : (
            <Placeholder name={open?.label ?? openKey} />
          )}
        </AppLayout>
      </HeemIconProvider>
    </div>
  );
}

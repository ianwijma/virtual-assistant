// Development only: screens that need a server, with fixed words, for pictures.
// Open /src/phone/preview/preview.html?view=call on the client's dev server.
// The views: figure, call, stage, sheet, menu, settings, card and card-done. With
// `&server=0.0.1-rc.5` the server runs another version than the app.
import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import { AppLayout, CallScreen, StageScreen, screenAreas } from "@heem/screens";
import {
  ComposedCard,
  Field,
  ReducedMotionProvider,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { createRoot } from "react-dom/client";
import butterfly from "../../../../../figures/butterfly/package/butterfly.zip?url";
import "../../safe-area.css";
import "../../styles.css";
import { AssistantFigure } from "../../screens/AssistantFigure";
import {
  fakeListeningApi,
  fakePhoneSettingsApi,
  fakeSettingsStore,
  SettingsView,
} from "../../settings";

/**
 * The real figure through one conversation: idle, listening from second 3 to 8,
 * and then ended with End, after which the server sends nothing more.
 */
function figureThroughAConversation() {
  const listeners = new Map<string, Set<(body: unknown) => void>>();
  const push = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) listener(body);
  };
  const bridge = {
    send: () => 0,
    request: async () => {
      const file = await fetch(butterfly);
      let bytes = "";
      for (const byte of new Uint8Array(await file.arrayBuffer()))
        bytes += String.fromCharCode(byte);
      return {
        body: {
          figure: {
            figure_id: "butterfly",
            figure_version: "1",
            package_hash: "preview",
            choices: {},
          },
          package_base64: btoa(bytes),
        },
      };
    },
    on: (type: string, listener: (body: unknown) => void) => {
      const known = listeners.get(type) ?? new Set();
      listeners.set(type, known.add(listener));
      return () => known.delete(listener);
    },
  } as unknown as Bridge;
  const drawn = window.setInterval(() => {
    if (!document.querySelector("[data-figure-drawn]")) return;
    window.clearInterval(drawn);
    document.title = "drawn";
    setTimeout(() => push("voice.state", { state: "listening" }), 3000);
    setTimeout(() => push("voice.closed", {}), 8000);
  }, 20);
  return (
    <AssistantFigure bridge={bridge} assistantId="juno" wholeHeight="320px" />
  );
}

const params = new URLSearchParams(location.search);
const view = params.get("view") ?? "call";
const appVersion = params.get("app") ?? "0.0.1-rc.6";
const version = {
  appVersion,
  serverVersion: params.get("server") ?? appVersion,
};
const nothing = () => {};
const barKeys = ["overview", "assistant", "timeline", "chat"];
const person = { name: "Robin", initial: "R", accent: "tide" } as const;

const figure = (
  <div
    className="rounded-full bg-accent-soft"
    style={{ height: "min(40dvh, 320px)", aspectRatio: "1" }}
  />
);
const call = {
  assistantName: "Juno",
  figure,
  state: "listening",
  time: "00:12",
  person: { name: "Robin", initial: "R" },
  muted: false,
  onMute: nothing,
  onChat: nothing,
  onEnd: nothing,
} as const;

const basic = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
const picker = {
  component: "DevicePicker",
  "@catalogId": "heem.local:cards/1",
  label: "Which devices?",
  choice: { "@path": "/devices" },
  several: true,
  choices: [
    { id: "Desk", name: "Desk", kind: "personal", form: "desktop" },
    { id: "Phone", name: "Phone", kind: "personal", form: "phone" },
    { id: "Tablet", name: "Tablet", kind: "household", form: "tablet" },
  ],
};
/** The card as the server sends it: without a button before, with one now. */
const cardParts =
  view === "card"
    ? [{ id: "root", ...picker }]
    : [
        {
          id: "root",
          component: "Column",
          "@catalogId": basic,
          children: ["content", "done_button"],
        },
        { id: "content", ...picker },
        {
          id: "done_button",
          component: "Button",
          "@catalogId": basic,
          child: "done_word",
          variant: "primary",
          action: { event: { name: "done" } },
        },
        {
          id: "done_word",
          component: "Text",
          "@catalogId": basic,
          text: "Done",
        },
      ];
const card = [
  {
    version: "1.0",
    createSurface: {
      surfaceId: "card",
      components: cardParts,
      dataModel: { devices: ["Desk", "Phone"] },
    },
  },
];

const layout = (content: React.ReactNode, openKey = "overview") => (
  <AppLayout
    areas={screenAreas}
    barKeys={barKeys}
    openKey={openKey}
    onOpen={nothing}
    onBarChange={nothing}
    startWithSheetOpen={view === "menu"}
    person={person}
    version={version}
  >
    {content}
  </AppLayout>
);

function shown() {
  switch (view) {
    case "figure":
      return figureThroughAConversation();
    case "call":
      return layout(<CallScreen {...call} />, "assistant");
    case "stage":
      return (
        <StageScreen
          {...call}
          chatShown
          entries={[
            { kind: "message", id: "1", side: "me", text: "Is it raining?" },
          ]}
          onSend={nothing}
          sideBar={() => null}
        />
      );
    case "sheet":
      return (
        <div className="relative h-dvh">
          <SheetLayer still>
            <Sheet title="A long sheet" onClose={nothing}>
              {Array.from({ length: 14 }, (_, index) => (
                <Field key={index} label={`Field ${index + 1}`} />
              ))}
            </Sheet>
          </SheetLayer>
        </div>
      );
    case "settings":
      return (
        <SettingsView
          store={fakeSettingsStore()}
          listeningApi={fakeListeningApi()}
          phoneSettingsApi={
            params.has("phone") ? fakePhoneSettingsApi() : undefined
          }
          hideListening={params.has("phone")}
          hideDesktopOnly={params.has("phone")}
          feedback={{ bridge: {} as Bridge, deviceForm: "phone" }}
          version={version}
          onLeave={nothing}
        />
      );
    case "menu":
      return layout(null);
    default:
      return (
        <div className="p-6">
          <ComposedCard messages={card} />
        </div>
      );
  }
}

const root = document.getElementById("root");
if (root) {
  document.documentElement.classList.add(params.get("scheme") ?? "light");
  createRoot(root).render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <div className="accent-tide min-h-screen bg-bg text-text">
          {shown()}
        </div>
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}

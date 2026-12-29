// Development only: the launcher as it is built, with made-up data, for
// pictures. The page has the size of the window:
// /src/launcher/preview/launcher.html?scheme=dark
// The app's own update: `&update=ready` (also `downloading`, `password`,
// `installing`, `restarting`, `failed`, `gone`), `&screen=update` for the
// update screen and `&server=0.0.1-rc.6` for an older home server.
// The settings window: `&view=settings`, with `&group=updates`.
import { PlatformProvider } from "@heem/app-frame/platform";
import {
  appUpdateFromUrl,
  fakeAppUpdateApi,
  fakeCardTextApi,
  fakeCommandKeysApi,
  type SettingsStore,
  SettingsView,
} from "@heem/app-frame/settings";
import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import { createRoot } from "react-dom/client";
import "../../styles.css";
import { platform } from "../../tauriPlatform";
import { LauncherArea } from "../LauncherArea";
import { LauncherView } from "../LauncherView";
import { sampleCore } from "./sampleCore";

const params = new URLSearchParams(location.search);
const nothing = () => {};
const usage = { scores: async () => new Map(), used: async () => {} };
const appUpdateApi = fakeAppUpdateApi(appUpdateFromUrl(location.search));
// Every setting as it starts. Nothing is kept.
const startingSettings: SettingsStore = {
  load: async () => [],
  save: async () => ({ applied: [], refused: [], denied: [] }),
};

const launcher = (
  <div className="accent-tide h-screen w-screen text-text">
    <LauncherView
      bridge={sampleCore}
      usage={usage}
      active
      assistantName="Juno"
      personId="p1"
      personName="Robin"
      appUpdateApi={appUpdateApi}
      updateAsked={params.get("screen") === "update" ? 1 : undefined}
      renderArea={(request, shown) => (
        <PlatformProvider platform={platform}>
          <LauncherArea
            bridge={sampleCore}
            request={request}
            shown={shown}
            onOpenSettings={nothing}
          />
        </PlatformProvider>
      )}
      onOpenAssistant={nothing}
      onOpenSettings={nothing}
      onClose={nothing}
    />
  </div>
);

const settings = (
  <div className="compact accent-tide text-text">
    <SettingsView
      store={startingSettings}
      appUpdateApi={appUpdateApi}
      cardTextApi={fakeCardTextApi()}
      commandKeysApi={fakeCommandKeysApi()}
      initialGroupId={params.get("group") ?? undefined}
      ownWindow={{ person: { name: "Robin", initial: "R", accent: "tide" } }}
      version={{ appVersion: "0.0.1-rc.5" }}
      hideListening
    />
  </div>
);

const root = document.getElementById("root");
if (root) {
  document.documentElement.classList.add(params.get("scheme") ?? "light");
  const isSettings = params.get("view") === "settings";
  // The settings take the compact sizes from the root, as the app does.
  if (isSettings) document.documentElement.classList.add("compact");
  createRoot(root).render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>{isSettings ? settings : launcher}</HeemIconProvider>
    </ReducedMotionProvider>,
  );
}

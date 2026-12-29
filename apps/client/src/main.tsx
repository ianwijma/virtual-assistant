import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import { createRoot } from "react-dom/client";
import { keepPageLogLines } from "./appLogLines";
import { PlatformProvider } from "./platform/PlatformProvider";
import "./safe-area.css";
import "./styles.css";
import { readBarSizes } from "./tauriPlatform/barSizes";

// First, so that errors during the start are kept too.
keepPageLogLines();
readBarSizes();

// No StrictMode: the walk through the screens runs its steps once.
// The walk is for development builds only.
const params = new URLSearchParams(location.search);
const walk = import.meta.env.DEV && params.has("walk");
// The launcher, the notification cards and the assistant are windows of their
// own, each with its own page of this bundle. Each page loads only its own root: `App` opens
// the app's bridge when it loads.
function loadPage() {
  switch (params.get("window")) {
    case "launcher":
      return import("./launcher/LauncherRoot").then(({ LauncherRoot }) => (
        <LauncherRoot />
      ));
    case "cards":
      return import("./notifications/CardsRoot").then(({ CardsRoot }) => (
        <CardsRoot />
      ));
    case "assistant":
      return import("./assistantWindow/AssistantRoot").then(
        ({ AssistantRoot }) => <AssistantRoot />,
      );
    default:
      return import("./App").then(({ App }) => (
        // No `light` or `dark` class: the tokens follow the device's appearance.
        <div className="min-h-screen bg-bg text-text">
          <App walk={walk} />
        </div>
      ));
  }
}
const root = document.getElementById("root");
if (root) {
  // After the page, so that a page without its core says so before anything else.
  loadPage().then(async (content) => {
    const { platform } = await import("./tauriPlatform");
    createRoot(root).render(
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <PlatformProvider platform={platform}>{content}</PlatformProvider>
        </HeemIconProvider>
      </ReducedMotionProvider>,
    );
  });
}

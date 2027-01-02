import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider, stopPinchZoom } from "@heem/ui";
import "./styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { clearCopy, keepWorkerScript, openBridge } from "./bridge";
import { browserPlatform } from "./browserPlatform";
import { PLACE_LOCK_NAME } from "./placeLock";
import { createTabPlace } from "./tabPlace";

// Not waited for: a touch on a notification comes in right from the start.
browserPlatform.keptPage.start();

/** The dev server has a stand-in for the kept page, which no build holds. */
async function platformOfPage() {
  // This way around: Vite drops the branch from a build, with what it imports.
  if (import.meta.env.DEV) {
    const { fakeKeptPage } = await import("./keptPage/fakeKeptPage");
    const asked = new URLSearchParams(window.location.search).get("state");
    const keptPage = fakeKeptPage(asked ?? "", browserPlatform.keptPage);
    return { ...browserPlatform, keptPage };
  }
  return browserPlatform;
}

const core = {
  open: openBridge,
  clearCopy,
  prepareClearing: () => void keepWorkerScript(),
};

// No StrictMode: the bridge is opened once.
const root = document.getElementById("root");
// An old browser has no `navigator.locks`.
const place = createTabPlace(navigator.locks, PLACE_LOCK_NAME);
if (root) {
  stopPinchZoom();
  const platform = await platformOfPage();
  createRoot(root).render(
    // No `light` or `dark` class: the tokens follow the device's appearance.
    <div className="min-h-[100dvh] bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <App place={place} core={core} platform={platform} />
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

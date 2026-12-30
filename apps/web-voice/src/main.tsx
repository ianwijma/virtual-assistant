import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import "./styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { clearCopy, keepWorkerScript, openBridge } from "./bridge";
import { browserPlatform } from "./browserPlatform";
import { isMeasuringPage } from "./measure/isMeasuringPage";
import { PLACE_LOCK_NAME } from "./placeLock";
import { createTabPlace } from "./tabPlace";

const core = {
  open: openBridge,
  clearCopy,
  prepareClearing: () => void keepWorkerScript(),
};

// No StrictMode: the bridge is opened once.
const root = document.getElementById("root");
// An old browser has no `navigator.locks`.
const place = createTabPlace(navigator.locks, PLACE_LOCK_NAME);
if (isMeasuringPage(window.location.href)) import("./measure/figure");
else if (root) {
  createRoot(root).render(
    // No `light` or `dark` class: the tokens follow the device's appearance.
    <div className="min-h-[100dvh] bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <App place={place} core={core} platform={browserPlatform} />
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

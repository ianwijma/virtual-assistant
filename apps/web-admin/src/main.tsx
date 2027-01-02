// First: it takes a sign-in link out of the address before anything else runs.
import "./openedLink";
import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider, stopPinchZoom } from "@heem/ui";
import "./styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { openBridge } from "./frame/bridge";
import { followKeyboard } from "./frame/followKeyboard";
import { keepPageLogLines } from "./report/pageLogLines";
import "./frame/screen.css";

// No StrictMode: the bridge is opened once.
const root = document.getElementById("root");
if (root) {
  stopPinchZoom();
  followKeyboard();
  keepPageLogLines();
  const bridge = await openBridge();
  createRoot(root).render(
    // `compact`: the admin panel uses the compact density. No `light` or
    // `dark` class: the tokens follow the device's appearance.
    <div className="compact min-h-[var(--screen-h)] bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <App bridge={bridge} />
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

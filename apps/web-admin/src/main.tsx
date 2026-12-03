import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import "@heem/ui/styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { openBridge } from "./frame/bridge";

// No StrictMode: the bridge is opened once.
const root = document.getElementById("root");
if (root) {
  const bridge = await openBridge();
  createRoot(root).render(
    // `compact`: the admin panel uses the compact density. No `light` or
    // `dark` class: the tokens follow the device's appearance.
    <div className="compact min-h-screen bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <App bridge={bridge} />
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

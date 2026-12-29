import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import "./styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { openBridge } from "./bridge";

// No StrictMode: the bridge is opened once.
const root = document.getElementById("root");
if (root) {
  const bridge = await openBridge();
  createRoot(root).render(
    // No `light` or `dark` class: the tokens follow the device's appearance.
    <div className="min-h-[100dvh] bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <App bridge={bridge} />
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

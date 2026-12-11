import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import "@heem/ui/styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./safe-area.css";

// No StrictMode: the walk through the screens runs its steps once.
// The walk is for development builds only.
const walk =
  import.meta.env.DEV && new URLSearchParams(location.search).has("walk");
const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    // No `light` or `dark` class: the tokens follow the device's appearance.
    <div className="min-h-screen bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <App walk={walk} />
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import "@heem/ui/styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";

// No StrictMode: the walk through the screens runs its steps once.
const walk = new URLSearchParams(location.search).has("walk");
const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <div className="light min-h-screen bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <App walk={walk} />
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import { createRoot } from "react-dom/client";
import { keepPageLogLines } from "./appLogLines";
import "./safe-area.css";
import "./styles.css";

// First, so that errors during the start are kept too.
keepPageLogLines();

// No StrictMode: the walk through the screens runs its steps once.
// The walk is for development builds only.
const params = new URLSearchParams(location.search);
const walk = import.meta.env.DEV && params.has("walk");
// The launcher is a window of its own, with its own page of this bundle. Each
// page loads only its own root: `App` opens the app's bridge when it loads.
const launcher = params.get("window") === "launcher";
const root = document.getElementById("root");
if (root) {
  const page = launcher
    ? import("./launcher/LauncherRoot").then(({ LauncherRoot }) => (
        <LauncherRoot />
      ))
    : import("./App").then(({ App }) => (
        // No `light` or `dark` class: the tokens follow the device's appearance.
        <div className="min-h-screen bg-bg text-text">
          <App walk={walk} />
        </div>
      ));
  page.then((content) => {
    createRoot(root).render(
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>{content}</HeemIconProvider>
      </ReducedMotionProvider>,
    );
  });
}

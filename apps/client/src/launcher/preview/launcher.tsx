// Development only: the launcher as it is built, with made-up data, for
// pictures. The page has the size of the window:
// /src/launcher/preview/launcher.html?scheme=dark
import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import { createRoot } from "react-dom/client";
import "../../styles.css";
import { PlatformProvider } from "../../platform/PlatformProvider";
import { platform } from "../../tauriPlatform";
import { LauncherArea } from "../LauncherArea";
import { LauncherView } from "../LauncherView";
import { sampleCore } from "./sampleCore";

const params = new URLSearchParams(location.search);
const nothing = () => {};
const usage = { scores: async () => new Map(), used: async () => {} };

const root = document.getElementById("root");
if (root) {
  document.documentElement.classList.add(params.get("scheme") ?? "light");
  createRoot(root).render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <div className="accent-tide h-screen w-screen text-text">
          <LauncherView
            bridge={sampleCore}
            usage={usage}
            active
            assistantName="Juno"
            personId="p1"
            personName="Robin"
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
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}

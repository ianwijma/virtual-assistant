import { HeemIconProvider } from "@heem/assets/icons";
import { Backdrop, ReducedMotionProvider } from "@heem/ui";
import "@heem/ui/styles.css";
import { createRoot } from "react-dom/client";
import { createFakeSpeechApi } from "../speech/api";
import { AiProvidersPage } from "./AiProvidersPage";
import { createFakeAiProvidersApi, type ProviderName } from "./api";

// Dev only: `?state=list` (default), `claude` or `openrouter`.
const state = new URLSearchParams(window.location.search).get("state");
const openedByState: Record<string, ProviderName> = {
  claude: "claude_code",
  openrouter: "openrouter",
};
const api = createFakeAiProvidersApi();
const speechApi = createFakeSpeechApi();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <div className="compact min-h-screen bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <Backdrop className="min-h-screen p-6">
            <div className="mx-auto max-w-2xl">
              <AiProvidersPage
                aiProvidersApi={api}
                speechApi={speechApi}
                initialOpened={openedByState[state ?? ""] ?? null}
              />
            </div>
          </Backdrop>
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

// Dev only: a log page full screen against the fake.
// ?view=summoning (default) | requests | access | audit
import { HeemIconProvider } from "@heem/assets/icons";
import { Backdrop, ReducedMotionProvider } from "@heem/ui";
import "@heem/ui/styles.css";
import { createRoot } from "react-dom/client";
import { createFakeLogsApi, LogsPage, type LogsView } from "./index";

const view = new URLSearchParams(window.location.search).get("view");
const api = createFakeLogsApi();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <div className="compact min-h-screen bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <Backdrop className="h-screen overflow-y-auto p-3">
            <div className="flex flex-col gap-4">
              <LogsPage
                api={api}
                view={(view as LogsView | null) ?? "summoning"}
              />
            </div>
          </Backdrop>
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

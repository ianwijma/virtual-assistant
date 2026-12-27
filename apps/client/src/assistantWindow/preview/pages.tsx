// Development only, for pictures: the main window with its assistant page, as a
// computer had it before the assistant's own window (?page=main), and the
// settings with the group "Assistant window" (?page=settings).
import { HeemIconProvider } from "@heem/assets/icons";
import { AppLayout, AssistantScreen, screenAreas } from "@heem/screens";
import { Backdrop, ReducedMotionProvider } from "@heem/ui";
import { createRoot } from "react-dom/client";
import listening from "../../../../../docs/design/visual/components/screens/figure/butterfly-listening.webp";
import {
  fakeCommandKeysApi,
  fakeListeningApi,
  fakeSettingsStore,
  SettingsView,
} from "../../settings";
import "../../styles.css";
import { fakeAssistantWindowApi } from "../assistantWindow";

const params = new URLSearchParams(location.search);
const nothing = () => {};

function MainWindow() {
  return (
    <Backdrop className="h-screen w-screen">
      <AppLayout
        areas={screenAreas}
        barKeys={["overview", "assistant", "timeline", "chat"]}
        openKey="assistant"
        onOpen={nothing}
        onBarChange={nothing}
        person={{ name: "Alex", initial: "A", accent: "tide" }}
      >
        <AssistantScreen
          assistantName="Juno"
          figure={<img src={listening} alt="" style={{ height: 256 }} />}
          widthClass="wide"
          onStartCall={nothing}
          chatShown={false}
          onToggleChat={nothing}
          entries={[]}
          onSend={nothing}
        />
      </AppLayout>
    </Backdrop>
  );
}

const settingsStore = fakeSettingsStore();
const listeningApi = fakeListeningApi();
const commandKeysApi = fakeCommandKeysApi();
const assistantWindowApi = fakeAssistantWindowApi();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <div
          className={`${params.get("scheme") ?? "light"} accent-tide min-h-screen bg-bg text-text`}
        >
          {params.get("page") === "settings" ? (
            <SettingsView
              store={settingsStore}
              listeningApi={listeningApi}
              commandKeysApi={commandKeysApi}
              assistantWindowApi={assistantWindowApi}
              initialGroupId="assistant_window"
            />
          ) : (
            <MainWindow />
          )}
        </div>
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}

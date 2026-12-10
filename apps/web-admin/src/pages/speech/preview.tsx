import { HeemIconProvider } from "@heem/assets/icons";
import { Backdrop, ReducedMotionProvider } from "@heem/ui";
import "@heem/ui/styles.css";
import { createRoot } from "react-dom/client";
import { createFakeSpeechApi } from "./api";
import { SpeechPage } from "./SpeechPage";

// Dev only: ?state=saved (default), changed or tested.
const state = new URLSearchParams(location.search).get("state") ?? "saved";
const speechApi = createFakeSpeechApi();

const changedDraft = {
  settings: {
    speechToText: "parakeet",
    textToSpeech: "kokoro",
    language: "en",
    voice: "heart",
    wakeSensitivity: 0.65,
  },
  devices: [
    {
      deviceId: "device-1",
      deviceName: "Kitchen tablet",
      wakeSensitivity: 0.4,
    },
    {
      deviceId: "device-2",
      deviceName: "Living room speaker",
      wakeSensitivity: 0.7,
    },
  ],
};

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <div className="compact min-h-screen bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <Backdrop className="min-h-screen p-6">
            <SpeechPage
              speechApi={speechApi}
              initialDraft={state === "changed" ? changedDraft : undefined}
              initialResults={
                state === "tested"
                  ? {
                      heardText: "What is the weather today?",
                      voicePlayed: true,
                      wakeWoke: true,
                    }
                  : undefined
              }
            />
          </Backdrop>
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

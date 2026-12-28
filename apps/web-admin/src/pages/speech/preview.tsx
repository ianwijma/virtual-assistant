import { HeemIconProvider } from "@heem/assets/icons";
import type { CloudVoiceState } from "@heem/bridge";
import { Backdrop, ReducedMotionProvider } from "@heem/ui";
import "@heem/ui/styles.css";
import { createRoot } from "react-dom/client";
import { interruptionTexts } from "../../turnTaking/turnTaking";
import { createFakeSpeechApi, type SpeechApi } from "./api";
import { SpeechPage } from "./SpeechPage";

// Dev only: ?state=saved (default), changed, listening, tested or elevenlabs (the
// ElevenLabs voice chosen, which shows the referral link). ?elevenlabs= and
// ?cartesia= give the state of a company, such as key_refused.
const query = new URLSearchParams(location.search);
const state = query.get("state") ?? "saved";
const fakeApi = createFakeSpeechApi(
  ["elevenlabs", "cartesia"].map((providerName) => ({
    providerName,
    keySecretName: `${providerName}_api_key`,
    state: (query.get(providerName) ?? "ready") as CloudVoiceState,
  })),
);
// ?parakeet= gives the reason why Parakeet cannot be loaded.
const reason = query.get("parakeet");
const speechApi: SpeechApi = {
  ...fakeApi,
  voiceList: async () => ({
    ...(await fakeApi.voiceList()),
    parakeet: reason ? { type: "failed", reason } : undefined,
  }),
};

const changedDraft = {
  settings: {
    speechToText: "local",
    textToSpeech: "kokoro",
    language: "en",
    voice: "heart",
    wakeSensitivity: 0.35,
    turnEndMs: 1500,
    interruption: interruptionTexts({ interruption_pause_after_ms: 1000 }),
    keepWrongMatchClips: false,
  },
  devices: [
    {
      deviceId: "device-1",
      deviceName: "Kitchen tablet",
      wakeSensitivity: 0.6,
    },
    {
      deviceId: "device-2",
      deviceName: "Living room speaker",
      wakeSensitivity: 0.3,
    },
  ],
};

const elevenLabsDraft = {
  ...changedDraft,
  settings: {
    ...changedDraft.settings,
    textToSpeech: "elevenlabs",
    voice: "elevenlabs:rachel",
  },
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
              initialDraft={
                state === "elevenlabs"
                  ? elevenLabsDraft
                  : state === "changed"
                    ? changedDraft
                    : undefined
              }
              initialResults={
                state === "tested"
                  ? {
                      heardText: "What is the weather today?",
                      voicePlayed: true,
                      wake: {
                        transcript: "Hey, Jeff.",
                        closest: { phrase: "Hey Jeff", score: 1, wakes: true },
                      },
                    }
                  : undefined
              }
              listening={state === "listening"}
            />
          </Backdrop>
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

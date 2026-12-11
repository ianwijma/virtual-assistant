// Dev only: the assistants section full screen against the fakes.
// ?state=heem (default) | new | juno
import { HeemIconProvider } from "@heem/assets/icons";
import { Backdrop, ReducedMotionProvider } from "@heem/ui";
import "@heem/ui/styles.css";
import { createRoot } from "react-dom/client";
import { createFakeAiProvidersApi } from "../ai/api";
import { createFakeSpeechApi } from "../speech/api";
import { AssistantsSection } from "./AssistantsSection";
import { createFakeAssistantsApi } from "./api";
import { newAssistantDraft, withModule } from "./assistantDraft";

const state = new URLSearchParams(window.location.search).get("state");
const assistantsApi = createFakeAssistantsApi();
const aiProvidersApi = createFakeAiProvidersApi();
const speechApi = createFakeSpeechApi();

let initialChosenId: string | undefined;
if (state === "heem") initialChosenId = "assistant-1";
if (state === "juno") {
  const juno = await assistantsApi.add(
    withModule(
      {
        ...newAssistantDraft(await aiProvidersApi.list()),
        assistantName: "Juno",
        wakePhrases: ["Hey Juno"],
      },
      "timers",
      true,
    ),
  );
  await aiProvidersApi.signIn("claude_code");
  await assistantsApi.update({
    ...juno,
    providerName: "claude_code",
    voice: "amy",
  });
  initialChosenId = juno.assistantId;
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <div className="compact min-h-screen bg-bg text-text">
      <ReducedMotionProvider reduced={false}>
        <HeemIconProvider>
          <Backdrop className="h-screen overflow-y-auto p-3">
            <AssistantsSection
              assistantsApi={assistantsApi}
              aiProvidersApi={aiProvidersApi}
              speechApi={speechApi}
              initialChosenId={initialChosenId}
              initialAdding={state === "new"}
            />
          </Backdrop>
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}

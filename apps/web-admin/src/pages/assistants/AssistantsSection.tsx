import { useCallback, useEffect, useState } from "react";
import type { AiProvider, AiProvidersApi } from "../ai/api";
import type { SpeechApi } from "../speech/api";
import { AssistantPage } from "./AssistantPage";
import { AssistantsList } from "./AssistantsList";
import type { Assistant, AssistantsApi } from "./api";

export type AssistantsSectionProps = {
  assistantsApi: AssistantsApi;
  aiProvidersApi: AiProvidersApi;
  speechApi: SpeechApi;
  /** Which assistant is chosen at first; the first one when left out. */
  initialChosenId?: string;
  /** Start with a new assistant open. */
  initialAdding?: boolean;
};

/** The assistants list and the page of the chosen one, side by side. */
export function AssistantsSection({
  assistantsApi,
  aiProvidersApi,
  speechApi,
  initialChosenId,
  initialAdding = false,
}: AssistantsSectionProps) {
  const [assistants, setAssistants] = useState<Assistant[]>([]);
  const [providers, setProviders] = useState<AiProvider[]>([]);
  const [chosenId, setChosenId] = useState<string | undefined>(initialChosenId);
  const [adding, setAdding] = useState(initialAdding);

  const reload = useCallback(async () => {
    const [listed, listedProviders] = await Promise.all([
      assistantsApi.list(),
      aiProvidersApi.list(),
    ]);
    setAssistants(listed);
    setProviders(listedProviders);
    return listed;
  }, [assistantsApi, aiProvidersApi]);

  useEffect(() => {
    reload()
      .then((listed) => setChosenId((now) => now ?? listed[0]?.assistantId))
      .catch(() => {});
  }, [reload]);

  const chosen = assistants.find((one) => one.assistantId === chosenId);
  return (
    <div className="grid min-w-0 grid-cols-[18rem_1fr] gap-3">
      <div className="flex min-w-0 flex-col gap-3 py-3">
        <h2 className="type-heading px-3">Assistants</h2>
        <AssistantsList
          assistants={assistants}
          providers={providers}
          chosenId={adding ? undefined : chosenId}
          onChoose={(assistantId) => {
            setAdding(false);
            setChosenId(assistantId);
          }}
          onAdd={() => setAdding(true)}
        />
      </div>
      <main className="min-w-0 p-6">
        {adding || chosen ? (
          <AssistantPage
            assistantsApi={assistantsApi}
            aiProvidersApi={aiProvidersApi}
            speechApi={speechApi}
            assistant={adding ? null : (chosen ?? null)}
            onSaved={(kept) => {
              setAdding(false);
              setChosenId(kept.assistantId);
              reload().catch(() => {});
            }}
            onRemoved={(removedId) => {
              setChosenId((now) => (now === removedId ? undefined : now));
              reload()
                .then((listed) =>
                  setChosenId((now) => now ?? listed[0]?.assistantId),
                )
                .catch(() => {});
            }}
          />
        ) : null}
      </main>
    </div>
  );
}

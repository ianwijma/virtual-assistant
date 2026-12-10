import { LeaveSheetLayer } from "@heem/ui";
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
  /** Which assistant is chosen at first; none when left out. */
  initialChosenId?: string;
  /** Start with a new assistant open. */
  initialAdding?: boolean;
};

/** Where the admin is going, held while the leave sheet asks first. */
type Destination = { kind: "assistant"; assistantId: string } | { kind: "add" };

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
  // Whether the page shows unsaved changes (decision 296).
  const [pageChanged, setPageChanged] = useState(false);
  // Where the admin wanted to go while changes were unsaved.
  const [asking, setAsking] = useState<Destination | null>(null);
  // Where to go once the Save pressed on the leave sheet has finished.
  const [afterSave, setAfterSave] = useState<Destination | null>(null);
  const [saveRequest, setSaveRequest] = useState(0);

  const reload = useCallback(async () => {
    const [listed, listedProviders] = await Promise.all([
      assistantsApi.list(),
      aiProvidersApi.list(),
    ]);
    setAssistants(listed);
    setProviders(listedProviders);
    return listed;
  }, [assistantsApi, aiProvidersApi]);

  // Nothing is chosen at first: the page column shows the quiet summary.
  useEffect(() => {
    reload().catch(() => {});
  }, [reload]);

  const goTo = (destination: Destination) => {
    if (destination.kind === "add") {
      setAdding(true);
    } else {
      setAdding(false);
      setChosenId(destination.assistantId);
    }
  };
  // Leaving a page with changes asks first: Save, Discard or Stay.
  const leaveTo = (destination: Destination) => {
    if (pageChanged) setAsking(destination);
    else goTo(destination);
  };

  const chosen = assistants.find((one) => one.assistantId === chosenId);
  return (
    <div className="grid min-w-0 grid-cols-[18rem_1fr] gap-3">
      <div className="flex min-w-0 flex-col gap-3 py-3">
        <h2 className="type-heading px-3">Assistants</h2>
        <AssistantsList
          assistants={assistants}
          providers={providers}
          chosenId={adding ? undefined : chosenId}
          onChoose={(assistantId) =>
            leaveTo({ kind: "assistant", assistantId })
          }
          onAdd={() => leaveTo({ kind: "add" })}
        />
      </div>
      <div className="relative min-w-0 p-6">
        {adding || chosen ? (
          <AssistantPage
            assistantsApi={assistantsApi}
            aiProvidersApi={aiProvidersApi}
            speechApi={speechApi}
            assistant={adding ? null : (chosen ?? null)}
            onChangedChange={setPageChanged}
            saveRequest={saveRequest}
            onSaved={(kept) => {
              if (afterSave) {
                goTo(afterSave);
                setAfterSave(null);
              } else {
                setAdding(false);
                setChosenId(kept.assistantId);
              }
              reload().catch(() => {});
            }}
            onDiscarded={() => setAdding(false)}
            onRemoved={(removedId) => {
              setChosenId((now) => (now === removedId ? undefined : now));
              reload().catch(() => {});
            }}
          />
        ) : (
          <p className="type-body m-0 text-text-2">
            Who the household talks to. Each assistant has its own name, voice,
            AI provider and abilities. Choose one, or add a new one.
          </p>
        )}
        {asking ? (
          <LeaveSheetLayer
            changes={["This assistant"]}
            onSave={() => {
              setAfterSave(asking);
              setAsking(null);
              setSaveRequest((now) => now + 1);
            }}
            onDiscard={() => {
              goTo(asking);
              setAsking(null);
            }}
            onStay={() => setAsking(null)}
          />
        ) : null}
      </div>
    </div>
  );
}

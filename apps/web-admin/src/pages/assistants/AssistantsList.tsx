import { Plus } from "@heem/assets/icons";
import { Avatar, Button, List, Row } from "@heem/ui";
import type { AiProvider } from "../ai/api";
import type { Assistant } from "./api";

export type AssistantsListProps = {
  assistants: Assistant[];
  /** Used for the provider's title in each row. */
  providers?: AiProvider[];
  chosenId?: string;
  onChoose: (assistantId: string) => void;
  onAdd: () => void;
};

/** The words under an assistant's name: whose it is, and what it thinks with. */
export function assistantSummary(
  assistant: Assistant,
  providers: AiProvider[] = [],
) {
  const scope = assistant.owner.kind === "household" ? "Household" : "Personal";
  const provider = providers.find(
    (one) => one.providerName === assistant.providerName,
  );
  return provider ? `${scope} · ${provider.title}` : scope;
}

/** The list column: the assistants, and a quiet button to add one. */
export function AssistantsList({
  assistants,
  providers,
  chosenId,
  onChoose,
  onAdd,
}: AssistantsListProps) {
  return (
    <>
      <List className="flex-1">
        {assistants.map((assistant) => (
          <Row
            key={assistant.assistantId}
            leading={<Avatar name={assistant.assistantName} />}
            title={assistant.assistantName}
            description={assistantSummary(assistant, providers)}
            selected={assistant.assistantId === chosenId}
            onClick={() => onChoose(assistant.assistantId)}
          />
        ))}
      </List>
      <Button
        kind="quiet"
        icon={<Plus />}
        className="self-start"
        onClick={onAdd}
      >
        Add an assistant
      </Button>
    </>
  );
}

import { Cloud, HardDrives, Lightning, Sparkle } from "@heem/assets/icons";
import type { Favourite } from "@heem/bridge";
import {
  Selector,
  type SelectorEntryKey,
  type SelectorEntryList,
} from "@heem/ui";
import { type ReactNode, useState } from "react";
import { modelFavourite } from "../speech/favourites";
import type { AiProvider, AiProvidersApi } from "./api";

const PROVIDER_MARKS: Record<AiProvider["providerName"], ReactNode> = {
  claude_code: <Sparkle />,
  codex: <Lightning />,
  openrouter: <Cloud />,
  ollama: <HardDrives />,
};

export type ModelSelectorProps = {
  aiProvidersApi: AiProvidersApi;
  /** The assistant's provider, whose models the selector lists; none while no provider is set up. */
  provider: AiProvider | undefined;
  /** The chosen model; blank shows "Choose a model". */
  modelName: string;
  favourites: readonly Favourite[];
  onFavouriteChange: (favourite: Favourite, on: boolean) => void;
  onChoose: (modelName: string) => void;
  label?: string;
};

/**
 * The model selector of the assistant's page. It lists the models of the
 * assistant's own provider, loaded when its panel is opened. Give it a `key`
 * of the provider so a changed provider starts with nothing loaded.
 */
export function ModelSelector(props: ModelSelectorProps) {
  const { aiProvidersApi, provider, modelName, favourites } = props;
  const [entryList, setEntryList] = useState<SelectorEntryList | undefined>();
  const providerName = provider?.providerName ?? "";
  const chosen: SelectorEntryKey | undefined =
    modelName === ""
      ? undefined
      : { providerId: providerName, entryId: modelName };
  const starred: SelectorEntryKey[] = favourites.flatMap((one) =>
    one.type === "model" && one.provider_name === providerName
      ? [{ providerId: providerName, entryId: one.model_name }]
      : [],
  );

  const load = () => {
    if (!provider) return;
    setEntryList({ state: "loading" });
    aiProvidersApi
      .models(provider.providerName)
      .then((models) =>
        setEntryList({
          state: "loaded",
          entries: models.map((one) => ({
            id: one.modelName,
            name: one.displayName,
          })),
        }),
      )
      .catch((error) =>
        setEntryList({
          state: "failed",
          message: error instanceof Error ? error.message : String(error),
        }),
      );
  };

  const choose = (entry: SelectorEntryKey) => props.onChoose(entry.entryId);

  return (
    <Selector
      label={props.label ?? "Model"}
      title="Choose a model"
      entryNoun={{ one: "model", other: "models" }}
      disabled={!provider}
      providers={
        provider
          ? [
              {
                id: provider.providerName,
                name: provider.title,
                description: provider.description,
                mark: PROVIDER_MARKS[provider.providerName],
                entryList,
              },
            ]
          : []
      }
      chosen={chosen}
      favourites={starred}
      onLoadEntries={load}
      onChoose={choose}
      onChooseByName={choose}
      chooseByNameTitle="Use a model by name"
      chooseByNameHint="Type the name the provider knows"
      onFavouriteToggle={(entry, on) =>
        props.onFavouriteChange(
          modelFavourite(entry.providerId, entry.entryId),
          on,
        )
      }
    />
  );
}

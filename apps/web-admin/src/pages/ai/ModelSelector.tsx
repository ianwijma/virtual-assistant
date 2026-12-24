import { Cloud, HardDrives, Lightning, Sparkle } from "@heem/assets/icons";
import type { Favourite } from "@heem/bridge";
import {
  Selector,
  type SelectorEntryKey,
  type SelectorEntryList,
} from "@heem/ui";
import { type ReactNode, useState } from "react";
import { modelFavourite } from "../speech/favourites";
import type { AiProvider, AiProvidersApi, ChosenModel } from "./api";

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
  const { provider, modelName } = props;
  return (
    <ProvidersModelSelector
      aiProvidersApi={props.aiProvidersApi}
      providers={provider ? [provider] : []}
      chosen={
        modelName === ""
          ? undefined
          : { providerName: provider?.providerName ?? "", modelName }
      }
      favourites={props.favourites}
      onFavouriteChange={props.onFavouriteChange}
      onChoose={(model) => props.onChoose(model.modelName)}
      label={props.label}
    />
  );
}

export type ProvidersModelSelectorProps = Pick<
  ModelSelectorProps,
  "aiProvidersApi" | "favourites" | "onFavouriteChange" | "label"
> & {
  /** The providers to choose from. */
  providers: readonly AiProvider[];
  chosen: ChosenModel | undefined;
  /**
   * The chosen model's provider when it is not one to choose from: its row
   * says so and does not open.
   */
  notSetUp?: AiProvider;
  onChoose: (model: ChosenModel) => void;
};

/**
 * A model of one of several providers. Each provider's models are loaded when
 * they are first needed. Give it a `key` of the providers so a changed set
 * starts with nothing loaded.
 */
export function ProvidersModelSelector(props: ProvidersModelSelectorProps) {
  const { aiProvidersApi, providers, chosen, notSetUp, favourites } = props;
  const [entryLists, setEntryLists] = useState<
    Record<string, SelectorEntryList>
  >({});
  const starred: SelectorEntryKey[] = favourites.flatMap((one) =>
    one.type === "model" &&
    providers.some((listed) => listed.providerName === one.provider_name)
      ? [{ providerId: one.provider_name, entryId: one.model_name }]
      : [],
  );

  const load = (providerId: string) => {
    const provider = providers.find((one) => one.providerName === providerId);
    if (!provider) return;
    const keep = (list: SelectorEntryList) =>
      setEntryLists((now) => ({ ...now, [providerId]: list }));
    keep({ state: "loading" });
    aiProvidersApi
      .models(provider.providerName)
      .then((models) =>
        keep({
          state: "loaded",
          entries: models.map((one) => ({
            id: one.modelName,
            name: one.displayName,
          })),
        }),
      )
      .catch((error) =>
        keep({
          state: "failed",
          message: error instanceof Error ? error.message : String(error),
        }),
      );
  };

  const choose = (entry: SelectorEntryKey) =>
    props.onChoose({
      providerName: entry.providerId,
      modelName: entry.entryId,
    });
  const shown = (provider: AiProvider) => ({
    id: provider.providerName,
    name: provider.title,
    description: provider.description,
    mark: PROVIDER_MARKS[provider.providerName],
  });

  return (
    <Selector
      label={props.label ?? "Model"}
      title="Choose a model"
      entryNoun={{ one: "model", other: "models" }}
      disabled={providers.length === 0}
      providers={[
        ...providers.map((provider) => ({
          ...shown(provider),
          entryList: entryLists[provider.providerName],
        })),
        ...(notSetUp
          ? [{ ...shown(notSetUp), blocked: { reason: "Not set up" } }]
          : []),
      ]}
      chosen={
        chosen && {
          providerId: chosen.providerName,
          entryId: chosen.modelName,
        }
      }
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

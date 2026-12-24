import { Banner, Button, SettingsGroup, SettingsLine } from "@heem/ui";
import type { SpeechApi } from "../speech/api";
import { useFavourites } from "../speech/favourites";
import {
  type AiProvider,
  type AiProvidersApi,
  type ChosenModel,
  canBeAsked,
  emailTextLine,
  NO_BACKGROUND_MODEL,
} from "./api";
import { ProvidersModelSelector } from "./ModelSelector";

/** The household's model for background work, as it is being edited. */
export function BackgroundModelGroup({
  aiProvidersApi,
  speechApi,
  providers,
  model,
  onChange,
}: {
  aiProvidersApi: AiProvidersApi;
  /** Keeps the person's favourite models. */
  speechApi: SpeechApi;
  /** Every provider the server lists. */
  providers: readonly AiProvider[];
  model: ChosenModel | null;
  onChange: (model: ChosenModel | null) => void;
}) {
  const { favourites, setFavourite, favouriteProblem } =
    useFavourites(speechApi);
  const usable = providers.filter(canBeAsked);
  const provider = providers.find(
    (one) => one.providerName === model?.providerName,
  );
  const askable = canBeAsked(provider);
  return (
    <SettingsGroup
      heading="Model for background work"
      sentence="Writes the summaries of new emails, and finds login codes the simple check misses."
    >
      {model === null ? (
        <SettingsLine>
          <Banner>{NO_BACKGROUND_MODEL}</Banner>
        </SettingsLine>
      ) : null}
      <SettingsLine>
        <div className="flex flex-col gap-1">
          <ProvidersModelSelector
            key={usable.map((one) => one.providerName).join()}
            aiProvidersApi={aiProvidersApi}
            providers={usable}
            notSetUp={askable ? undefined : provider}
            chosen={model ?? undefined}
            favourites={favourites}
            onFavouriteChange={setFavourite}
            onChoose={onChange}
          />
          {model ? (
            <span className="type-caption tracking-[0]! text-text-2">
              {emailTextLine(provider?.title ?? model.providerName, askable)}
            </span>
          ) : null}
        </div>
        {model ? (
          <Button
            size="small"
            className="self-start"
            onClick={() => onChange(null)}
          >
            Use no model
          </Button>
        ) : null}
      </SettingsLine>
      {favouriteProblem ? (
        <SettingsLine>
          <Banner kind="error">{favouriteProblem}</Banner>
        </SettingsLine>
      ) : null}
    </SettingsGroup>
  );
}

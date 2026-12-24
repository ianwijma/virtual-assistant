import { Banner, Button, SettingsGroup, SettingsLine } from "@heem/ui";
import type { SpeechApi } from "../speech/api";
import { useFavourites } from "../speech/favourites";
import {
  type AiProvider,
  type AiProvidersApi,
  type ChosenModel,
  canDoBackgroundWork,
  emailTextLine,
  NO_BACKGROUND_MODEL,
  NO_BACKGROUND_WORK_PROVIDER,
} from "./api";
import { ProvidersModelSelector } from "./ModelSelector";

export const BACKGROUND_MODEL_HEADING = "Model for background work";

/** The household's model for background work, as it is being edited. */
export function BackgroundModelGroup({
  aiProvidersApi,
  speechApi,
  providers,
  model,
  stillUsed,
  onChange,
}: {
  aiProvidersApi: AiProvidersApi;
  /** Keeps the person's favourite models. */
  speechApi: SpeechApi;
  /** Every provider the server lists. */
  providers: readonly AiProvider[];
  model: ChosenModel | null;
  /** What the server holds, when saving `model` failed: that still decides where emails go. */
  stillUsed?: ChosenModel | null;
  onChange: (model: ChosenModel | null) => void;
}) {
  const { favourites, setFavourite, favouriteProblem } =
    useFavourites(speechApi);
  const usable = providers.filter(canDoBackgroundWork);
  const providerOf = (one: ChosenModel | null) =>
    providers.find((listed) => listed.providerName === one?.providerName);
  const provider = providerOf(model);
  const askable = canDoBackgroundWork(provider);
  /** Where the text of new emails goes with this model. */
  const lineFor = (one: ChosenModel | null) => {
    if (one === null) return NO_BACKGROUND_MODEL;
    const its = providerOf(one);
    return emailTextLine(
      its?.title ?? one.providerName,
      canDoBackgroundWork(its),
    );
  };
  return (
    <SettingsGroup
      heading={BACKGROUND_MODEL_HEADING}
      sentence="Writes the summaries of new emails, and finds login codes the simple check misses."
    >
      {model === null ? (
        <SettingsLine>
          {stillUsed ? (
            <Banner kind="warning">{lineFor(stillUsed)}</Banner>
          ) : (
            <Banner>{NO_BACKGROUND_MODEL}</Banner>
          )}
        </SettingsLine>
      ) : null}
      {usable.length === 0 ? (
        <SettingsLine>
          <Banner kind="warning">{NO_BACKGROUND_WORK_PROVIDER}</Banner>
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
              {lineFor(stillUsed === undefined ? model : stillUsed)}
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

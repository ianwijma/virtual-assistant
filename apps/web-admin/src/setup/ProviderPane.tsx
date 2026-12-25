import { Cloud, HardDrives, Sparkle } from "@heem/assets/icons";
import {
  Banner,
  Choice,
  Field,
  Link,
  RadioGroup,
  Selector,
  type SelectorEntryList,
} from "@heem/ui";
import { type ReactNode, useEffect, useRef, useState } from "react";
import type { AiProvidersApi } from "../pages/ai/api";
import type { useTypedSecret } from "../typed/useTyped";
import { SETUP_STEP_NAMES } from "./firstRun";
import { SetupPane } from "./Pane";
import { useAction } from "./useAction";

/** A provider the set-up offers. */
export type SetupProviderName = "openrouter" | "ollama";

type SetupProvider = {
  name: SetupProviderName;
  title: string;
  description: string;
  mark: ReactNode;
  /** It needs an API key; the key field is hidden for the rest. */
  needsKey: boolean;
};

// The default model of each provider is an open question, so none is filled in.
// Claude Code and Codex are not offered here: the server does not save them in
// the first-run set-up. They are set up from the AI providers page.
const PROVIDERS: readonly SetupProvider[] = [
  {
    name: "openrouter",
    title: "OpenRouter",
    description: "Many models on the internet, paid per use.",
    mark: <Cloud />,
    needsKey: true,
  },
  {
    name: "ollama",
    title: "Ollama",
    description: "Free models on your own server.",
    mark: <HardDrives />,
    needsKey: false,
  },
];

/** OpenRouter is chosen first. */
export const DEFAULT_PROVIDER: SetupProviderName = "openrouter";

const OPENROUTER_KEYS_LINK = "https://openrouter.ai/settings/keys";

/** Models to start with for someone who knows none. A press chooses one. */
const OPENROUTER_EXAMPLES = [
  "google/gemini-3.5-flash-lite",
  "openai/gpt-5.4-mini",
  "anthropic/claude-haiku-5.5",
];
const OLLAMA_EXAMPLE = "qwen3:8b";

const KEY_FIRST = "Enter the API key first.";

export function ProviderPane(props: {
  aiProvidersApi: AiProvidersApi;
  provider: SetupProviderName;
  model: string;
  apiKey: ReturnType<typeof useTypedSecret>;
  onProviderChange: (provider: SetupProviderName) => void;
  onModelChange: (model: string) => void;
  onBack?: () => void;
  onContinue: (
    providerName: string,
    modelName: string,
    apiKey: string,
  ) => Promise<void>;
}) {
  const { aiProvidersApi, model } = props;
  const { secret: apiKey, setSecret: setApiKey, typeAgain } = props.apiKey;
  const action = useAction();
  const provider =
    PROVIDERS.find((one) => one.name === props.provider) ?? PROVIDERS[0];
  if (!provider) return null;
  const chooseModel = (chosen: string) => {
    props.onModelChange(chosen);
    action.clear();
  };

  return (
    <SetupPane
      step={4}
      steps={SETUP_STEP_NAMES.length}
      symbol={Sparkle}
      title="AI provider"
      lead="Choose what the assistant thinks with."
      onBack={props.onBack}
      waiting={action.busy}
      onContinue={() =>
        action.run(async () => {
          if (model.trim() === "") throw new Error("Choose a model first.");
          await props.onContinue(
            provider.name,
            model.trim(),
            provider.needsKey ? apiKey.trim() : "",
          );
        })
      }
    >
      <RadioGroup
        value={provider.name}
        onValueChange={(value) => {
          props.onProviderChange(value as SetupProviderName);
          // A model belongs to its provider.
          props.onModelChange("");
          action.clear();
        }}
      >
        {PROVIDERS.map((one) => (
          <Choice
            key={one.name}
            value={one.name}
            title={one.title}
            description={one.description}
          />
        ))}
      </RadioGroup>
      {provider.needsKey ? (
        <Field
          label="API key"
          type="password"
          hint={
            <>
              Make one at{" "}
              <Link
                href={OPENROUTER_KEYS_LINK}
                target="_blank"
                rel="noopener noreferrer"
              >
                openrouter.ai
              </Link>{" "}
              and copy it here. It starts with sk-or.
            </>
          }
          value={apiKey}
          onValueChange={setApiKey}
          message={typeAgain ? "Enter the API key again." : undefined}
        />
      ) : null}
      <div className="flex flex-col gap-1">
        <SetupModelSelector
          key={provider.name}
          aiProvidersApi={aiProvidersApi}
          provider={provider}
          apiKey={apiKey.trim()}
          model={model}
          onChoose={chooseModel}
        />
        {provider.name === "openrouter" ? (
          <div className="type-caption flex flex-col items-start gap-1 text-text-2">
            <span>Not sure? Press one of these:</span>
            {OPENROUTER_EXAMPLES.map((example) => (
              <Link key={example} onClick={() => chooseModel(example)}>
                {example}
              </Link>
            ))}
          </div>
        ) : (
          <span className="type-caption text-text-2">
            The list shows the models Ollama has on your server. Is it empty?
            Run <code>ollama pull {OLLAMA_EXAMPLE}</code> there first.
          </span>
        )}
      </div>
      {action.problem ? <Banner kind="error">{action.problem}</Banner> : null}
    </SetupPane>
  );
}

/**
 * The models of the chosen provider, asked from the server when the list is
 * opened. OpenRouter's list needs its key, so a typed key is saved first; the
 * set-up saves the same key again on Continue. A model can also be typed.
 */
function SetupModelSelector(props: {
  aiProvidersApi: AiProvidersApi;
  provider: SetupProvider;
  apiKey: string;
  model: string;
  onChoose: (model: string) => void;
}) {
  const { aiProvidersApi, provider, apiKey } = props;
  const [entryList, setEntryList] = useState<SelectorEntryList>();
  // Only the answer for the key that is typed now counts.
  const currentKey = useRef(apiKey);
  useEffect(() => {
    if (currentKey.current === apiKey) return;
    currentKey.current = apiKey;
    setEntryList(undefined);
  }, [apiKey]);

  const load = async () => {
    const keep = (list: SelectorEntryList) => {
      if (currentKey.current === apiKey) setEntryList(list);
    };
    keep({ state: "loading" });
    try {
      if (provider.needsKey && apiKey !== "") {
        await aiProvidersApi.saveKey(provider.name, apiKey);
      }
      const models = await aiProvidersApi.models(provider.name);
      keep({
        state: "loaded",
        entries: models.map((one) => ({
          id: one.modelName,
          name: one.displayName,
        })),
      });
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      // Without a typed key the server may still hold one, so it is asked. It
      // says "<provider> is not set up" (`list_models` in the server's
      // `admin/models.rs`) only when it has none.
      const noKey =
        provider.needsKey && apiKey === "" && /not set up/i.test(message);
      keep({ state: "failed", message: noKey ? KEY_FIRST : message });
    }
  };

  return (
    <Selector
      label="Model"
      title="Choose a model"
      entryNoun={{ one: "model", other: "models" }}
      providers={[
        {
          id: provider.name,
          name: provider.title,
          description: provider.description,
          mark: provider.mark,
          entryList,
        },
      ]}
      chosen={
        props.model === ""
          ? undefined
          : { providerId: provider.name, entryId: props.model }
      }
      onLoadEntries={() => void load()}
      onChoose={(entry) => props.onChoose(entry.entryId)}
      onChooseByName={(entry) => props.onChoose(entry.entryId)}
      chooseByNameTitle="Use a model by name"
      chooseByNameHint={
        provider.name === "openrouter" ? OPENROUTER_EXAMPLES[0] : OLLAMA_EXAMPLE
      }
    />
  );
}

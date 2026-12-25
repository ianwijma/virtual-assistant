import {
  Banner,
  Button,
  Chip,
  Field,
  PageHead,
  SaveBar,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import type { SpeechApi } from "../speech/api";
import {
  type AiProvider,
  type AiProvidersApi,
  type ChosenModel,
  DEFAULT_OLLAMA_ADDRESS,
  type ProviderName,
} from "./api";
import {
  BACKGROUND_MODEL_HEADING,
  BackgroundModelGroup,
} from "./BackgroundModelGroup";

/** The name of what is not saved on this page, kept for the tab. */
export const AI_PROVIDERS_FORM = "panel/ai-providers";

type KeptPage = {
  openedName: ProviderName | null;
  address?: string;
  keyTyped: boolean;
  modelEdit?: ChosenModel | null;
};

const SHARED_USE_RISK =
  "A subscription is meant for ordinary, individual use. Shared household use can lead to the vendor closing the account.";
const CLAUDE_TERMS_RISK =
  "Anthropic's terms do not allow another application to offer the sign-in of a Claude plan or to send requests through it.";

const CODEX_COMMERCIAL_RISK =
  "Codex's sign-in is not meant for commercial services.";

/** What the Address field shows when it opens: the kept address, else the default. */
const addressShown = (provider: AiProvider) =>
  provider.address ?? DEFAULT_OLLAMA_ADDRESS;

/** The risks shown before the Sign in button. Claude and Codex have a second one. */
function SignInRisks({ providerName }: { providerName: ProviderName }) {
  return (
    <div className="flex flex-col gap-2">
      <Banner kind="warning">{SHARED_USE_RISK}</Banner>
      {providerName === "claude_code" ? (
        <Banner kind="warning">{CLAUDE_TERMS_RISK}</Banner>
      ) : null}
      {providerName === "codex" ? (
        <Banner kind="warning">{CODEX_COMMERCIAL_RISK}</Banner>
      ) : null}
    </div>
  );
}

/** What an opened provider shows, by how it is set up. */
function ProviderOpened(props: {
  provider: AiProvider;
  keyDraft: string;
  /** A key was typed before the browser loaded the page again. */
  keyLost: boolean;
  onKeyDraft: (key: string) => void;
  working: boolean;
  onSignIn: () => void;
  onSignOut: () => void;
}) {
  const { provider, keyDraft, onKeyDraft, working, onSignIn, onSignOut } =
    props;
  if (provider.setUpWith === "key") {
    return (
      <SettingsLine>
        <Field
          label="Key"
          type="password"
          value={keyDraft}
          placeholder={
            provider.setUp
              ? "A key is kept. Type to replace it."
              : "Paste the key"
          }
          message={
            props.keyLost && keyDraft === ""
              ? "Enter the key again."
              : undefined
          }
          onValueChange={onKeyDraft}
        />
      </SettingsLine>
    );
  }
  if (provider.setUpWith === "sign_in") {
    return (
      <SettingsLine>
        <SignInRisks providerName={provider.providerName} />
        {provider.setUp ? (
          <Button
            kind="default"
            className="self-start"
            waiting={working}
            onClick={onSignOut}
          >
            Sign out
          </Button>
        ) : (
          <Button
            kind="primary"
            className="self-start"
            waiting={working}
            onClick={onSignIn}
          >
            Sign in
          </Button>
        )}
      </SettingsLine>
    );
  }
  return (
    <SettingsLine>
      <Field
        label="Address"
        value={keyDraft}
        placeholder={DEFAULT_OLLAMA_ADDRESS}
        onValueChange={onKeyDraft}
      />
    </SettingsLine>
  );
}

const sameModel = (one: ChosenModel | null, other: ChosenModel | null) =>
  one?.providerName === other?.providerName &&
  one?.modelName === other?.modelName;

const wordsOf = (error: unknown) =>
  error instanceof Error ? error.message : String(error);

/**
 * The AI providers page: one row per provider, the opened one shows how to set
 * it up. Under them, the model for background work.
 */
export function AiProvidersPage({
  aiProvidersApi,
  speechApi,
  initialOpened = null,
  onChangedChange,
  saveRequest,
}: {
  aiProvidersApi: AiProvidersApi;
  /** Keeps the person's favourite models. */
  speechApi: SpeechApi;
  /** For the preview only: the provider that starts opened. */
  initialOpened?: ProviderName | null;
  /** Tells the host whether the page holds unsaved changes. */
  onChangedChange?: (changed: boolean) => void;
  /** The host asks for a save by raising this number. */
  saveRequest?: number;
}) {
  const [providers, setProviders] = useState<AiProvider[]>([]);
  // What the browser threw away with the page is put back. A key never is.
  const [kept] = useState(() => keptTyped<KeptPage>(AI_PROVIDERS_FORM));
  const [openedName, setOpenedName] = useState<ProviderName | null>(
    kept?.openedName ?? initialOpened,
  );
  const [keyDraft, setKeyDraft] = useState(kept?.address ?? "");
  const [keyLost, setKeyLost] = useState(kept?.keyTyped ?? false);
  const [working, setWorking] = useState(false);
  const [problem, setProblem] = useState("");
  // The stored model for background work: undefined while it is read.
  const [savedModel, setSavedModel] = useState<ChosenModel | null>();
  // The choice that is not saved yet: undefined is none.
  const [modelEdit, setModelEdit] = useState<ChosenModel | null | undefined>(
    kept?.modelEdit,
  );
  // Why the stored model could not be read; stays in the group's place.
  const [modelReadProblem, setModelReadProblem] = useState("");
  // A save left the choice of a model unsaved: the stored one is still in use.
  const [modelNotSaved, setModelNotSaved] = useState(false);

  useEffect(() => {
    let current = true;
    aiProvidersApi.list().then((listed) => {
      if (!current) return;
      setProviders(listed);
      // Open again after a reload, with an address that was not edited: it
      // shows what the server holds now.
      const ollama = listed.find((one) => one.providerName === "ollama");
      if (
        ollama &&
        kept?.openedName === "ollama" &&
        kept.address === undefined
      ) {
        setKeyDraft(addressShown(ollama));
      }
    });
    aiProvidersApi.backgroundModel().then(
      (stored) => {
        if (!current) return;
        setSavedModel(stored);
        setModelReadProblem("");
      },
      (error) => {
        if (current) setModelReadProblem(wordsOf(error));
      },
    );
    return () => {
      current = false;
    };
  }, [aiProvidersApi, kept]);

  const replace = (changed: AiProvider) =>
    setProviders((now) =>
      now.map((one) =>
        one.providerName === changed.providerName ? changed : one,
      ),
    );

  const open = (provider: AiProvider) => {
    const closing = provider.providerName === openedName;
    setOpenedName(closing ? null : provider.providerName);
    setKeyLost(false);
    setProblem("");
    // An address is not secret: the kept one (or the default) fills the field.
    setKeyDraft(
      !closing && provider.providerName === "ollama"
        ? addressShown(provider)
        : "",
    );
  };

  const run = async (action: () => Promise<AiProvider>) => {
    setWorking(true);
    setProblem("");
    try {
      const kept = await action();
      replace(kept);
      setKeyDraft(kept.providerName === "ollama" ? addressShown(kept) : "");
    } catch (error) {
      setProblem(wordsOf(error));
    } finally {
      setWorking(false);
    }
  };

  const opened = providers.find((one) => one.providerName === openedName);
  // An address kept as shown is no change; the default of a provider not set up is one.
  const startValue =
    opened?.providerName === "ollama" ? addressShown(opened) : "";
  const keyChanged =
    !!opened &&
    keyDraft.trim() !== "" &&
    (keyDraft !== startValue ||
      (opened.providerName === "ollama" && !opened.setUp));
  const model = modelEdit === undefined ? savedModel : modelEdit;
  const modelChanged =
    modelEdit !== undefined &&
    savedModel !== undefined &&
    !sameModel(modelEdit, savedModel);
  // The provider and the model of one choice are one change.
  const changeCount = Number(keyChanged) + Number(modelChanged);

  const changed = changeCount > 0;
  // Until the providers are read nothing is known to be changed: what was kept stays.
  // Only what was edited is kept: anything else would come back as an edit, and
  // a save would write it over what someone else has set since.
  const isAddress = openedName === "ollama";
  const typed: KeptPage = {
    openedName,
    address: isAddress && keyDraft !== startValue ? keyDraft : undefined,
    keyTyped: !isAddress && (keyChanged || keyLost),
    modelEdit: modelChanged || savedModel === undefined ? modelEdit : undefined,
  };
  useKeptWhileOpen(
    AI_PROVIDERS_FORM,
    providers.length === 0
      ? kept
      : changed || keyLost || typed.modelEdit !== undefined
        ? typed
        : undefined,
  );
  useEffect(() => {
    onChangedChange?.(changed);
  }, [changed, onChangedChange]);
  useEffect(
    () => () => {
      onChangedChange?.(false);
    },
    [onChangedChange],
  );
  /** What the server now holds. A choice made while `sent` was on its way stays. */
  const keepModel = (sent: ChosenModel | null, kept: ChosenModel | null) => {
    setSavedModel(kept);
    setModelEdit((now) => (now === sent ? undefined : now));
    setModelNotSaved(false);
  };
  // One after the other: a failure shows its line and keeps what is left.
  const save = async () => {
    if (changeCount === 0) return;
    setWorking(true);
    setProblem("");
    let modelLeft = modelChanged;
    try {
      // First, so nothing that fails keeps email text going to an AI.
      if (modelChanged && modelEdit === null) {
        keepModel(null, await aiProvidersApi.clearBackgroundModel());
        modelLeft = false;
      }
      if (openedName && keyChanged) {
        const kept = await (openedName === "ollama"
          ? aiProvidersApi.saveAddress(openedName, keyDraft)
          : aiProvidersApi.saveKey(openedName, keyDraft));
        replace(kept);
        setKeyDraft(kept.providerName === "ollama" ? addressShown(kept) : "");
      }
      // After the provider it may need.
      if (modelChanged && modelEdit) {
        keepModel(
          modelEdit,
          await aiProvidersApi.setBackgroundModel(modelEdit),
        );
        modelLeft = false;
      }
    } catch (error) {
      setModelNotSaved(modelLeft);
      setProblem(wordsOf(error));
    } finally {
      setWorking(false);
    }
  };
  // The host asks for a save by raising `saveRequest`.
  const saveNow = useRef(save);
  saveNow.current = save;
  const lastRequest = useRef(saveRequest);
  useEffect(() => {
    if (saveRequest === lastRequest.current) return;
    lastRequest.current = saveRequest;
    saveNow.current();
  }, [saveRequest]);

  return (
    <div className="flex flex-col gap-4">
      <PageHead
        title="AI providers"
        sentence="Several can be set up. Each assistant uses exactly one."
      />
      <SettingsGroup heading="Providers">
        {providers.map((provider) => {
          const isOpened = provider.providerName === openedName;
          return (
            <div key={provider.providerName} className="flex flex-col">
              <button
                type="button"
                aria-expanded={isOpened}
                onClick={() => open(provider)}
                className="flex items-center gap-3 border-0 bg-transparent px-pad py-3 text-left text-text"
              >
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="type-body">{provider.title}</span>
                  <span className="type-label text-text-2">
                    {provider.description}
                  </span>
                </span>
                <Chip kind={provider.setUp ? "success" : "label"} dot>
                  {provider.setUp ? "Set up" : "Not set up"}
                </Chip>
              </button>
              {isOpened ? (
                <ProviderOpened
                  provider={provider}
                  keyDraft={keyDraft}
                  keyLost={keyLost}
                  onKeyDraft={(key) => {
                    setKeyDraft(key);
                    setKeyLost(false);
                  }}
                  working={working}
                  onSignIn={() =>
                    run(() => aiProvidersApi.signIn(provider.providerName))
                  }
                  onSignOut={() =>
                    run(() => aiProvidersApi.signOut(provider.providerName))
                  }
                />
              ) : null}
            </div>
          );
        })}
      </SettingsGroup>
      {model !== undefined && providers.length > 0 ? (
        <BackgroundModelGroup
          aiProvidersApi={aiProvidersApi}
          speechApi={speechApi}
          providers={providers}
          model={model}
          stillUsed={modelNotSaved ? savedModel : undefined}
          onChange={setModelEdit}
        />
      ) : null}
      {modelReadProblem ? (
        <SettingsGroup heading={BACKGROUND_MODEL_HEADING}>
          <SettingsLine>
            <Banner kind="error">{modelReadProblem}</Banner>
          </SettingsLine>
        </SettingsGroup>
      ) : null}
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      <SaveBar
        className="sticky bottom-3 z-[2]"
        changeCount={changeCount}
        saving={working}
        onDiscard={() => {
          setKeyDraft(startValue);
          setKeyLost(false);
          setModelEdit(undefined);
          setModelNotSaved(false);
          setProblem("");
        }}
        onSave={save}
      />
    </div>
  );
}

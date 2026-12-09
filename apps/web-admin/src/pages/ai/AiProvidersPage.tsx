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
import { useEffect, useState } from "react";
import {
  type AiProvider,
  type AiProvidersApi,
  DEFAULT_OLLAMA_ADDRESS,
  type ProviderName,
} from "./api";

const SHARED_USE_RISK =
  "A subscription is meant for ordinary, individual use. Shared household use can lead to the vendor closing the account.";
const CLAUDE_TERMS_RISK =
  "Anthropic's terms do not allow another application to offer the sign-in of a Claude plan or to send requests through it.";

/** The risks shown before the Sign in button. Claude has a second one. */
function SignInRisks({ providerName }: { providerName: ProviderName }) {
  return (
    <div className="flex flex-col gap-2">
      <Banner kind="warning">{SHARED_USE_RISK}</Banner>
      {providerName === "claude_code" ? (
        <Banner kind="warning">{CLAUDE_TERMS_RISK}</Banner>
      ) : null}
    </div>
  );
}

/** What an opened provider shows, by how it is set up. */
function ProviderOpened(props: {
  provider: AiProvider;
  keyDraft: string;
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
        placeholder={
          provider.setUp
            ? "An address is kept. Type to replace it."
            : DEFAULT_OLLAMA_ADDRESS
        }
        onValueChange={onKeyDraft}
      />
    </SettingsLine>
  );
}

/** The AI providers page: one row per provider, the opened one shows how to set it up. */
export function AiProvidersPage({
  aiProvidersApi,
  initialOpened = null,
}: {
  aiProvidersApi: AiProvidersApi;
  /** For the preview only: the provider that starts opened. */
  initialOpened?: ProviderName | null;
}) {
  const [providers, setProviders] = useState<AiProvider[]>([]);
  const [openedName, setOpenedName] = useState<ProviderName | null>(
    initialOpened,
  );
  const [keyDraft, setKeyDraft] = useState("");
  const [working, setWorking] = useState(false);
  const [problem, setProblem] = useState("");

  useEffect(() => {
    let current = true;
    aiProvidersApi.list().then((listed) => {
      if (current) setProviders(listed);
    });
    return () => {
      current = false;
    };
  }, [aiProvidersApi]);

  const replace = (changed: AiProvider) =>
    setProviders((now) =>
      now.map((one) =>
        one.providerName === changed.providerName ? changed : one,
      ),
    );

  const open = (provider: AiProvider) => {
    const closing = provider.providerName === openedName;
    setOpenedName(closing ? null : provider.providerName);
    setProblem("");
    // The default address is offered only where none is kept yet.
    setKeyDraft(
      !closing && provider.providerName === "ollama" && !provider.setUp
        ? DEFAULT_OLLAMA_ADDRESS
        : "",
    );
  };

  const run = async (action: () => Promise<AiProvider>) => {
    setWorking(true);
    setProblem("");
    try {
      replace(await action());
      setKeyDraft("");
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      setWorking(false);
    }
  };

  const changeCount = openedName && keyDraft.trim() !== "" ? 1 : 0;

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
                  onKeyDraft={setKeyDraft}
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
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      <SaveBar
        changeCount={changeCount}
        saving={working}
        onDiscard={() => setKeyDraft("")}
        onSave={() => {
          if (!openedName) return;
          run(() =>
            openedName === "ollama"
              ? aiProvidersApi.saveAddress(openedName, keyDraft)
              : aiProvidersApi.saveKey(openedName, keyDraft),
          );
        }}
      />
    </div>
  );
}

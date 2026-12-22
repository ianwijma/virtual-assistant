import {
  EnvelopeSimple,
  HandWaving,
  House,
  Lock,
  Microphone,
  Sparkle,
} from "@heem/assets/icons";
import type { Bridge, MailSecurity } from "@heem/bridge";
import {
  Banner,
  Character,
  Choice,
  Code,
  Field,
  RadioGroup,
  Select,
} from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { formatSize, ModelRows, overallPercent } from "../models/ModelRows";
import {
  askModels,
  downloadProblem,
  unlessLost,
  useModelStates,
} from "../models/modelStates";
import { ReferralLink } from "../ReferralLink";
import { ELEVENLABS_LINK } from "../referralLinks";
import { type AssistantInterface, DEFAULT_ASSISTANT_NAME } from "./assistants";
import {
  confirmCode,
  type Household,
  keepPageLocation,
  type Opened,
  registerBrowser,
  requestCode,
  SETUP_STEP_NAMES,
  saveAiProvider,
  saveAiProviderOnServer,
  saveHousehold,
  saveMailAccount,
  saveSpeech,
} from "./firstRun";
import { SetupPane } from "./Pane";

const STEPS = 6;

const PORT_PROBLEM = "The port must be between 1 and 65535.";

// English is the only language at first, as in the device set-up.
const LANGUAGES = [{ value: "en", label: "English" }];

// "Hello" in a fixed handful of languages, around the figure.
const GREETINGS = ["Hello", "Hallo", "Hola", "Bonjour", "Ciao", "Olá"];

const SECURITY_OPTIONS: { value: MailSecurity; label: string }[] = [
  { value: "tls", label: "TLS" },
  { value: "start_tls", label: "StartTLS" },
  { value: "none", label: "No encryption" },
];

// The default model of each provider is an open question, so none is filled in.
const PROVIDERS = [
  { value: "claude_code", title: "Claude Code" },
  { value: "codex", title: "Codex" },
  { value: "openrouter", title: "OpenRouter" },
  { value: "ollama", title: "Ollama" },
];

// OpenRouter is chosen first until the other providers run on the server.
const DEFAULT_PROVIDER = "openrouter";

// The providers that need an API key; the key field is hidden for the rest.
const PROVIDERS_WITH_KEY = ["openrouter"];

/** Runs an async action with a busy flag and one line about what went wrong. */
function useAction() {
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setProblem("");
    try {
      await action();
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  };
  return { busy, problem, run, clear: () => setProblem("") };
}

/** The six steps of the first run, one after the other. */
export function SetupScreen(props: {
  bridge: Bridge;
  assistants: AssistantInterface;
  onDone: (opened: Opened) => void;
  /** Whether the server already has the mail account. */
  mailAccountSet: boolean;
  /**
   * After a reload: the step to go on at, with what the server knows. The
   * device is there once the browser is signed in.
   */
  resume?: { step: number; householdName: string; device?: string };
}) {
  const { bridge, assistants, onDone, resume, mailAccountSet } = props;
  const [step, setStep] = useState(resume?.step ?? 0);
  const [language, setLanguage] = useState("en");
  const [adminEmail, setAdminEmail] = useState("");
  const [householdName, setHouseholdName] = useState(
    resume?.householdName ?? "",
  );
  const [household, setHousehold] = useState<Household | undefined>();
  const [device, setDevice] = useState<string | undefined>(resume?.device);

  useEffect(() => {
    keepPageLocation(bridge, `setup/${SETUP_STEP_NAMES[step]}`);
  }, [bridge, step]);
  const [provider, setProvider] = useState(DEFAULT_PROVIDER);
  const [model, setModel] = useState("");
  const [apiKey, setApiKey] = useState("");

  // A saved mail account is not asked again: the welcome goes on to the email.
  const next = () =>
    setStep((now) => (now === 0 && mailAccountSet ? 2 : now + 1));
  // Once the browser is signed in, the earlier steps are done on the server:
  // no way back to them (the sign-in cannot be repeated). Before that, Back
  // goes on to the mail step, so a wrong mail account can be corrected.
  const locked =
    device !== undefined && (step <= 3 || (resume && step <= resume.step));
  const back = locked ? undefined : () => setStep((now) => now - 1);

  if (step === 0) {
    return (
      <SetupPane
        step={0}
        steps={STEPS}
        symbol={HandWaving}
        top={<Figure />}
        title="Hello"
        lead="I am your home's assistant. Let us begin."
        continueLabel="Get started"
        onContinue={next}
      >
        <Select
          label="Language"
          options={LANGUAGES}
          value={language}
          onValueChange={setLanguage}
        />
      </SetupPane>
    );
  }
  if (step === 1) {
    return <MailPane bridge={bridge} onBack={back} onContinue={next} />;
  }
  if (step === 2) {
    return (
      <SignInPane
        bridge={bridge}
        onBack={back}
        onContinue={(email, ownDevice) => {
          setAdminEmail(email);
          setDevice(ownDevice);
          next();
        }}
      />
    );
  }
  if (step === 3) {
    return (
      <HouseholdPane
        bridge={bridge}
        name={householdName}
        onNameChange={setHouseholdName}
        onBack={back}
        onContinue={next}
      />
    );
  }
  if (step === 4) {
    return (
      <ProviderPane
        provider={provider}
        model={model}
        apiKey={apiKey}
        onProviderChange={setProvider}
        onModelChange={setModel}
        onApiKeyChange={setApiKey}
        onBack={back}
        onContinue={async (providerName, modelName, key) => {
          const learned = {
            householdName: householdName || "Heem",
            adminEmail,
            language,
            assistantName: DEFAULT_ASSISTANT_NAME,
            providerName,
            modelName,
          };
          // The real server makes the default assistant when it saves the
          // AI provider. The mock stands in for it with the fake interface.
          setHousehold(
            !import.meta.env.DEV
              ? await saveAiProviderOnServer(bridge, learned, key)
              : await saveAiProvider(assistants, learned),
          );
          next();
        }}
      />
    );
  }
  return (
    <SpeechPane
      bridge={bridge}
      language={language}
      onBack={back}
      onContinue={() => {
        // After a reload the learned values are gone: the server has them.
        onDone({
          householdName: household?.householdName ?? (householdName || "Heem"),
          device,
          household,
        });
      }}
    />
  );
}

/** The butterfly's place: the figure with "Hello" in other languages around it. */
function Figure() {
  return (
    <div className="flex flex-col items-center gap-2" aria-hidden="true">
      <div className="type-label flex flex-wrap justify-center gap-x-3 text-text-3">
        {GREETINGS.slice(1, 4).map((word) => (
          <span key={word}>{word}</span>
        ))}
      </div>
      <Character size={64} />
      <div className="type-label flex flex-wrap justify-center gap-x-3 text-text-3">
        {GREETINGS.slice(4).map((word) => (
          <span key={word}>{word}</span>
        ))}
      </div>
    </div>
  );
}

function MailPane(props: {
  bridge: Bridge;
  onBack?: () => void;
  onContinue: () => void;
}) {
  const [host, setHost] = useState("");
  const [port, setPort] = useState("465");
  const [security, setSecurity] = useState<MailSecurity>("tls");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [fromAddress, setFromAddress] = useState("");
  const action = useAction();
  const portProblem = action.problem === PORT_PROBLEM;

  const submit = () =>
    action.run(async () => {
      const portNumber = Number(port);
      if (
        port.trim() === "" ||
        !Number.isInteger(portNumber) ||
        portNumber < 1 ||
        portNumber > 65535
      ) {
        throw new Error(PORT_PROBLEM);
      }
      await saveMailAccount(props.bridge, {
        host,
        port: portNumber,
        security,
        username,
        password,
        fromAddress,
      });
      props.onContinue();
    });

  return (
    <SetupPane
      step={1}
      steps={STEPS}
      symbol={EnvelopeSimple}
      title="Mail account"
      lead="The assistant sends its codes from this account."
      onBack={props.onBack}
      waiting={action.busy}
      onContinue={submit}
    >
      <Field label="Host" value={host} onValueChange={setHost} />
      <div className="grid grid-cols-2 gap-3">
        <Field
          label="Port"
          type="number"
          value={port}
          onValueChange={setPort}
          error={portProblem}
          message={portProblem ? action.problem : undefined}
        />
        <Select
          label="Security"
          options={SECURITY_OPTIONS}
          value={security}
          onValueChange={(value) => setSecurity(value as MailSecurity)}
        />
      </div>
      <Field label="User name" value={username} onValueChange={setUsername} />
      <Field
        label="Password"
        type="password"
        value={password}
        onValueChange={setPassword}
      />
      <Field
        label="From address"
        type="email"
        value={fromAddress}
        onValueChange={setFromAddress}
        message={portProblem ? undefined : action.problem || undefined}
      />
    </SetupPane>
  );
}

/**
 * The email step and the code step. In the set-up it is step 2 of the dots;
 * with `plain` it is the sign-in form of a household that is set up: no dots,
 * the title "Sign in", and `notice` shown until the first try.
 */
export function SignInPane(props: {
  bridge: Bridge;
  onBack?: () => void;
  plain?: boolean;
  notice?: string;
  /** May throw: the line is shown under the field. */
  onContinue: (email: string, device: string) => void | Promise<void>;
}) {
  const [email, setEmail] = useState("");
  // The address the code was mailed to; the code step uses this, not the field.
  const [sentTo, setSentTo] = useState<string | undefined>();
  const codeSent = sentTo !== undefined;
  const [code, setCode] = useState("");
  const action = useAction();

  const sendCode = () =>
    action.run(async () => {
      await requestCode(props.bridge, email);
      setSentTo(email);
    });
  const checkCode = () =>
    action.run(async () => {
      if (sentTo === undefined) return;
      await confirmCode(props.bridge, sentTo, code);
      const device = await registerBrowser(props.bridge, navigator.userAgent);
      await props.onContinue(sentTo, device);
    });
  const problem = action.problem || props.notice || "";

  return (
    <SetupPane
      step={2}
      steps={props.plain ? 0 : STEPS}
      symbol={Lock}
      title={props.plain ? "Sign in" : "Your email"}
      lead={
        codeSent
          ? `Enter the code sent to ${sentTo}.`
          : props.plain
            ? "We mail you a code."
            : "You are the first admin. We mail you a code."
      }
      onBack={props.onBack}
      waiting={action.busy}
      continueOff={codeSent ? code.length < 6 : email.trim() === ""}
      onContinue={codeSent ? checkCode : sendCode}
      quietLink={
        codeSent
          ? {
              label: "Use another email",
              onClick: () => {
                setSentTo(undefined);
                setCode("");
                action.clear();
              },
            }
          : undefined
      }
    >
      {codeSent ? (
        <Code
          className="self-center"
          value={code}
          onValueChange={(value) => {
            setCode(value);
            action.clear();
          }}
          error={action.problem !== ""}
          message={action.problem}
        />
      ) : (
        <Field
          label="Email"
          type="email"
          value={email}
          onValueChange={setEmail}
          disabled={action.busy}
          message={problem || undefined}
        />
      )}
    </SetupPane>
  );
}

function HouseholdPane(props: {
  bridge: Bridge;
  name: string;
  onNameChange: (name: string) => void;
  onBack?: () => void;
  onContinue: () => void;
}) {
  const action = useAction();
  const submit = () =>
    action.run(async () => {
      await saveHousehold(props.bridge, props.name || "Heem");
      props.onContinue();
    });
  return (
    <SetupPane
      step={3}
      steps={STEPS}
      symbol={House}
      title="Your household"
      lead="Give your home a name."
      onBack={props.onBack}
      waiting={action.busy}
      onContinue={submit}
    >
      <Field
        label="Name"
        placeholder="Heem"
        value={props.name}
        onValueChange={props.onNameChange}
        message={action.problem || undefined}
      />
    </SetupPane>
  );
}

function ProviderPane(props: {
  provider: string;
  model: string;
  apiKey: string;
  onProviderChange: (provider: string) => void;
  onModelChange: (model: string) => void;
  onApiKeyChange: (apiKey: string) => void;
  onBack?: () => void;
  onContinue: (
    providerName: string,
    modelName: string,
    apiKey: string,
  ) => Promise<void>;
}) {
  const { provider, model, apiKey } = props;
  const action = useAction();

  const choose = props.onProviderChange;
  const subscription = provider === "claude_code" || provider === "codex";
  const needsKey = PROVIDERS_WITH_KEY.includes(provider);

  return (
    <SetupPane
      step={4}
      steps={STEPS}
      symbol={Sparkle}
      title="AI provider"
      lead="Choose what the assistant thinks with."
      onBack={props.onBack}
      waiting={action.busy}
      onContinue={() =>
        action.run(() =>
          props.onContinue(
            provider,
            model.trim(),
            needsKey ? apiKey.trim() : "",
          ),
        )
      }
    >
      <RadioGroup value={provider} onValueChange={choose}>
        {PROVIDERS.map((one) => (
          <Choice key={one.value} value={one.value} title={one.title} />
        ))}
      </RadioGroup>
      <Field label="Model" value={model} onValueChange={props.onModelChange} />
      {needsKey ? (
        <Field
          label="API key"
          type="password"
          value={apiKey}
          onValueChange={props.onApiKeyChange}
        />
      ) : null}
      {subscription ? (
        <Banner kind="warning">
          Using one subscription for the whole household may get the account
          closed.
          {provider === "claude_code"
            ? " Anthropic's terms do not allow another application to offer the Claude sign-in."
            : ""}
        </Banner>
      ) : null}
      {action.problem ? <Banner kind="error">{action.problem}</Banner> : null}
    </SetupPane>
  );
}

/**
 * The speech step. It lists the models the assistant starts with. On Continue
 * it saves the speech settings, asks the server to download the models that are
 * not in place, and waits, with progress, until they are. When a download
 * stops, Retry asks again and "Skip for now" goes on without the models: the
 * Speech page offers the download later. Every way on saves the speech
 * settings first, and every call to the server has a time limit.
 */
export function SpeechPane(props: {
  bridge: Bridge;
  language: string;
  onBack?: () => void;
  onContinue: () => void;
}) {
  const { bridge } = props;
  const action = useAction();
  const { models, problem: listProblem } = useModelStates(bridge);
  // Continue was pressed: the step goes on by itself once every model is in place.
  const [started, setStarted] = useState(false);

  const downloading =
    models?.some((one) => one.stage.type === "downloading") ?? false;
  const failed = (models ?? []).flatMap((one) =>
    one.stage.type === "failed"
      ? [{ name: one.display_name, reason: one.stage.reason }]
      : [],
  );
  const stopped = !downloading && failed.length > 0;
  const allInstalled =
    models !== undefined &&
    models.length > 0 &&
    models.every((one) => one.stage.type === "installed");

  const onContinue = useRef(props.onContinue);
  onContinue.current = props.onContinue;
  // The step goes on once, however it is reached: by itself, or by Skip.
  const gone = useRef(false);
  const goOn = useCallback(() => {
    if (gone.current) return;
    gone.current = true;
    onContinue.current();
  }, []);
  useEffect(() => {
    if (started && allInstalled) goOn();
  }, [started, allInstalled, goOn]);

  // Every way on from here saves the speech settings first, once: a second
  // save of the same values would only add rows to the audit log. Each call to
  // the server has a time limit, so the step never waits for ever.
  const savedFor = useRef<string | undefined>(undefined);
  const save = async () => {
    if (savedFor.current === props.language) return;
    await unlessLost(bridge, saveSpeech(bridge, props.language));
    savedFor.current = props.language;
  };
  // Continue and Retry end here: the step goes on once every model is in place.
  const submit = () =>
    action.run(async () => {
      await save();
      if (allInstalled) {
        goOn();
        return;
      }
      await unlessLost(bridge, askModels(bridge, "models.download"));
      setStarted(true);
    });
  const skip = () =>
    action.run(async () => {
      await save();
      goOn();
    });

  const lead = stopped
    ? "The download stopped."
    : downloading
      ? "Downloading the models. This can take a few minutes."
      : allInstalled
        ? "The small local models are already in place."
        : models
          ? `The assistant starts with small local models. About ${formatSize(models.reduce((sum, one) => sum + one.byte_count, 0))} in total.`
          : "The assistant starts with small local models.";
  const problem = downloadProblem(
    failed.map((one) => one.name),
    failed.map((one) => one.reason),
  );

  return (
    <SetupPane
      step={5}
      steps={STEPS}
      symbol={Microphone}
      title="Speech"
      lead={lead}
      onBack={props.onBack}
      backOff={downloading}
      waiting={action.busy}
      continueOff={downloading}
      continueLabel={
        downloading
          ? `Downloading ${overallPercent(models ?? [])}%`
          : stopped
            ? "Retry"
            : undefined
      }
      onContinue={submit}
      secondary={
        stopped
          ? { label: "Skip for now", onClick: skip, disabled: action.busy }
          : undefined
      }
    >
      {models ? (
        <ModelRows
          models={models}
          showProgress={started || downloading || stopped}
        />
      ) : null}
      {stopped ? (
        <>
          <Banner kind="error">
            <span className="[overflow-wrap:anywhere]">
              {problem.heading ? <strong>{problem.heading} </strong> : null}
              {problem.sentence}
            </span>
          </Banner>
          <p className="type-body m-[0] text-center text-text-2">
            You can download the models later on the Speech page.
          </p>
        </>
      ) : null}
      {!action.busy && !downloading && !stopped ? (
        <p className="type-label m-[0] flex flex-col items-center gap-1 text-center text-text-2">
          <span>You can add a cloud voice later, such as</span>
          <ReferralLink
            href={ELEVENLABS_LINK.address}
            isReferralAddress={ELEVENLABS_LINK.isReferralAddress}
          >
            ElevenLabs
          </ReferralLink>
        </p>
      ) : null}
      {action.problem || listProblem ? (
        <Banner kind="error">{action.problem || listProblem}</Banner>
      ) : null}
    </SetupPane>
  );
}

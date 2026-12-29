import { HandWaving, House, Lock, Microphone } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  GoogleCodeBox,
  OPEN_GOOGLE,
  useGoogleCode,
  useHasGoogle,
} from "@heem/screens";
import { Banner, Code, Field, Select } from "@heem/ui";
import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  DownloadFailure,
  formatSize,
  ModelRows,
  overallPercent,
} from "../models/ModelRows";
import { askModels, unlessLost, useModelStates } from "../models/modelStates";
import {
  type AiProvidersApi,
  createFakeAiProvidersApi,
  createServerAiProvidersApi,
  DEFAULT_OLLAMA_ADDRESS,
} from "../pages/ai/api";
import { ReferralLink } from "../ReferralLink";
import { ELEVENLABS_LINK } from "../referralLinks";
import { browserTimeZone, timeZoneOptions } from "../timeZones";
import { forgetTyped, keepTyped } from "../typed/keptTyped";
import { useTyped, useTypedSecret } from "../typed/useTyped";
import { type AssistantInterface, DEFAULT_ASSISTANT_NAME } from "./assistants";
import {
  confirmCode,
  type Household,
  HouseholdAddressChanged,
  type HouseholdRefusal,
  keepPageLocation,
  type Opened,
  registerBrowser,
  requestCode,
  SETUP_STEP_NAMES,
  saveAiProvider,
  saveAiProviderOnServer,
  saveHousehold,
  saveSpeech,
  TIME_ZONE_NOT_KNOWN,
} from "./firstRun";
import { EMPTY_MAIL_DRAFT, MailPane } from "./MailPane";
import { SetupPane } from "./Pane";
import { DEFAULT_PROVIDER, ProviderPane } from "./ProviderPane";
import { useAction } from "./useAction";
import { WelcomeFigure } from "./WelcomeFigure";

const STEPS = SETUP_STEP_NAMES.length;

// English is the only language at first, as in the device set-up.
const LANGUAGES = [{ value: "en", label: "English" }];

// "Hello" in a fixed handful of languages, around the figure.
const GREETINGS = ["Hello", "Hallo", "Hola", "Bonjour", "Ciao", "Olá"];

/** The models of a provider: from the server, or in the dev server from a fake whose Ollama is there. */
function createSetupAiProvidersApi(bridge: Bridge): AiProvidersApi {
  if (!import.meta.env.DEV) return createServerAiProvidersApi(bridge);
  const fake = createFakeAiProvidersApi();
  void fake.saveAddress("ollama", DEFAULT_OLLAMA_ADDRESS);
  return fake;
}

/** The six steps of the first run, one after the other. */
export function SetupScreen(props: {
  bridge: Bridge;
  assistants: AssistantInterface;
  onDone: (opened: Opened) => void;
  /** Whether the server already has the mail account. */
  mailAccountSet: boolean;
  /** The household address `setup.needed` suggests; it may arrive or change later. */
  suggestedHouseholdAddress?: string;
  /**
   * After a reload: the step to go on at, with what the server knows. The
   * device is there once the browser is signed in.
   */
  resume?: { step: number; householdName: string; device?: string };
}) {
  const { bridge, assistants, onDone, resume, mailAccountSet } = props;
  // The household's address as the admin last saw it in this tab: saved by the
  // household step, or named when another window changed it. Kept over a reload,
  // so the AI provider never fixes one that this tab did not show.
  const [seenAddress, setSeenAddress] = useTyped<string | undefined>(
    "setup/seen-household-address",
    undefined,
  );
  // Without one, the address is shown before the AI provider fixes it.
  const [step, setStep] = useState(
    resume?.step === 4 && seenAddress === undefined ? 3 : (resume?.step ?? 0),
  );
  // What is typed is kept for the tab, until the set-up is done: for a step the
  // person goes back to, and for a page the phone's browser loads again.
  const [language, setLanguage] = useTyped("setup/language", "en");
  const [adminEmail, setAdminEmail] = useTyped("setup/admin-email", "");
  const [householdName, setHouseholdName] = useTyped(
    "setup/household",
    resume?.householdName ?? "",
  );
  const [timeZone, setTimeZone] = useTyped(
    "setup/time-zone",
    browserTimeZone(),
  );
  // Undefined until the person types: the field then follows the suggestion.
  const [typedAddress, setTypedAddress] = useTyped<string | undefined>(
    "setup/household-address",
    undefined,
  );
  const [household, setHousehold] = useState<Household | undefined>();
  const [device, setDevice] = useState<string | undefined>(resume?.device);

  useEffect(() => {
    keepPageLocation(bridge, `setup/${SETUP_STEP_NAMES[step]}`);
  }, [bridge, step]);
  const [mailDraft, setMailDraft] = useTyped("setup/mail", EMPTY_MAIL_DRAFT);
  const mailPassword = useTypedSecret("setup/mail-password");
  const [provider, setProvider] = useTyped("setup/provider", DEFAULT_PROVIDER);
  const [model, setModel] = useTyped("setup/model", "");
  const apiKey = useTypedSecret("setup/api-key");
  const aiProvidersApi = useMemo(
    () => createSetupAiProvidersApi(bridge),
    [bridge],
  );

  // A saved mail account is not asked again: the welcome goes on to the email.
  const next = () =>
    setStep((now) => (now === 0 && mailAccountSet ? 2 : now + 1));
  // Once the browser is signed in, the earlier steps are done on the server:
  // no way back to them (the sign-in cannot be repeated). Before that, Back
  // goes on to the mail step, so a wrong mail account can be corrected.
  // After a reload no way back either, except to the household step while its
  // address is not fixed yet: until the AI provider is saved.
  const addressOpen = step === 4 && household === undefined;
  const locked =
    device !== undefined &&
    (step <= 3 || (resume && step <= resume.step && !addressOpen));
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
    return (
      <MailPane
        bridge={bridge}
        draft={mailDraft}
        onDraftChange={setMailDraft}
        password={mailPassword}
        onBack={back}
        onContinue={next}
      />
    );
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
        language={language}
        onNameChange={setHouseholdName}
        timeZone={timeZone}
        onTimeZoneChange={setTimeZone}
        address={typedAddress ?? props.suggestedHouseholdAddress ?? ""}
        onAddressChange={setTypedAddress}
        // The saved AI provider has fixed it.
        fixedAddress={household && seenAddress}
        onBack={back}
        onContinue={(address) => {
          setSeenAddress(address.trim());
          next();
        }}
      />
    );
  }
  if (step === 4) {
    return (
      <ProviderPane
        aiProvidersApi={aiProvidersApi}
        provider={provider}
        model={model}
        apiKey={apiKey}
        onProviderChange={setProvider}
        onModelChange={setModel}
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
          try {
            setHousehold(
              !import.meta.env.DEV
                ? await saveAiProviderOnServer(
                    bridge,
                    learned,
                    seenAddress ?? "",
                    key,
                  )
                : await saveAiProvider(assistants, learned),
            );
          } catch (error) {
            // The line names the new one, so Continue takes that and no later
            // one. The household step shows the server's.
            if (error instanceof HouseholdAddressChanged) {
              setSeenAddress(error.stored);
              setTypedAddress(undefined);
            }
            throw error;
          }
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
        forgetTyped("setup/");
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
      <WelcomeFigure />
      <div className="type-label flex flex-wrap justify-center gap-x-3 text-text-3">
        {GREETINGS.slice(4).map((word) => (
          <span key={word}>{word}</span>
        ))}
      </div>
    </div>
  );
}

const SENT_TO_FORM = "sign-in/code-sent-to";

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
  // Both are kept for the tab: a person leaves the page to read the mail.
  const [email, setEmail] = useTyped("sign-in/email", "");
  // The address the code was mailed to; the code step uses this, not the field.
  const [sentTo, setSentTo] = useTyped<string | undefined>(
    SENT_TO_FORM,
    undefined,
  );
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
      forgetTyped("sign-in/");
      await props.onContinue(sentTo, device);
    });
  // The first admin is made with a mailed code: nobody has linked anything yet.
  const hasGoogle = useHasGoogle(props.bridge, props.plain ?? false);
  const google = useGoogleCode(props.bridge, "signIn", async () => {
    const device = await registerBrowser(props.bridge, navigator.userAgent);
    forgetTyped("sign-in/");
    await props.onContinue("", device);
  });
  // Whoever comes back to this step later asks for a new code.
  const goBack = props.onBack && {
    onBack: () => {
      keepTyped(SENT_TO_FORM, undefined);
      props.onBack?.();
    },
  };
  const problem = action.problem || google.problem || props.notice || "";

  if (google.code) {
    const { verification_url } = google.code;
    return (
      <SetupPane
        step={2}
        steps={0}
        symbol={Lock}
        title="Sign in with Google"
        lead="Type this code on Google's page, here or on another device. Then come back."
        continueLabel={OPEN_GOOGLE}
        onContinue={() => window.open(verification_url, "_blank", "noopener")}
        quietLink={{ label: "Use my email", onClick: google.stop }}
      >
        <GoogleCodeBox code={google.code} />
      </SetupPane>
    );
  }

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
      {...goBack}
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
      otherWay={
        hasGoogle && !codeSent
          ? {
              label: "Sign in with Google",
              waiting: google.isStarting,
              onClick: () => {
                action.clear();
                void google.start();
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

// The refusals that are shown on the address field.
const ADDRESS_REFUSED_LINES: Partial<
  Record<HouseholdRefusal | "household_address_empty", string>
> = {
  household_address_empty: "Enter the address of your home.",
  household_address_not_valid:
    "This is not an address Heem can use. Enter a number address or a domain name, without https:// or a port.",
  household_address_fixed:
    "The address is already chosen and cannot be changed yet.",
};

const ADDRESS_ELSEWHERE_LINE =
  "This address does not lead to this server yet. You can go on, but devices will not find it there until it does.";

function HouseholdPane(props: {
  bridge: Bridge;
  name: string;
  /** The language chosen on the welcome, saved with the name. */
  language: string;
  /** Starts as the browser's own. */
  timeZone: string;
  onTimeZoneChange: (timeZone: string) => void;
  onNameChange: (name: string) => void;
  address: string;
  onAddressChange: (address: string) => void;
  /** The saved address, once it cannot be changed any more. */
  fixedAddress?: string;
  onBack?: () => void;
  onContinue: (address: string) => void;
}) {
  const action = useAction();
  // What is being saved stays on screen, also when a suggestion arrives.
  const [sent, setSent] = useState("");
  const address =
    props.fixedAddress ?? (action.busy ? sent : undefined) ?? props.address;
  const warningId = useId();
  // A refusal holds for the address it was given for.
  const [refused, setRefused] = useState<{
    reason: HouseholdRefusal | "household_address_empty";
    address: string;
  }>();
  const zoneRefused = refused?.reason === "time_zone_not_known";
  const addressRefused =
    refused?.address === address ? refused.reason : undefined;
  const elsewhere = addressRefused === "household_address_elsewhere";
  const submit = () => {
    setSent(address);
    return action.run(async () => {
      if (address.trim() === "") {
        setRefused({ reason: "household_address_empty", address });
        return;
      }
      const reason = await saveHousehold(props.bridge, {
        name: props.name || "Heem",
        language: props.language,
        timeZone: props.timeZone,
        address,
        confirmed: elsewhere,
      });
      if (reason) setRefused({ reason, address });
      else props.onContinue(address);
    });
  };
  return (
    <SetupPane
      step={3}
      steps={STEPS}
      symbol={House}
      title="Your household"
      lead="Give your home a name, and check its time zone and address."
      onBack={props.onBack}
      waiting={action.busy}
      continueLabel={elsewhere ? "Continue anyway" : undefined}
      continueDescribedBy={elsewhere ? warningId : undefined}
      onContinue={submit}
    >
      <Field
        label="Name"
        placeholder="Heem"
        value={props.name}
        onValueChange={props.onNameChange}
        disabled={action.busy}
        message={action.problem || undefined}
      />
      <Select
        label="Time zone"
        disabled={action.busy}
        options={timeZoneOptions(props.timeZone)}
        value={props.timeZone}
        onValueChange={(timeZone) => {
          action.clear();
          if (zoneRefused) setRefused(undefined);
          props.onTimeZoneChange(timeZone);
        }}
      />
      {zoneRefused ? <Banner kind="error">{TIME_ZONE_NOT_KNOWN}</Banner> : null}
      <Field
        label="Address"
        value={address}
        onValueChange={props.onAddressChange}
        disabled={action.busy}
        readOnly={props.fixedAddress !== undefined}
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
        hint={
          props.fixedAddress === undefined
            ? "Keep this address fixed in your router, or enter a domain name you own."
            : ADDRESS_REFUSED_LINES.household_address_fixed
        }
        message={addressRefused && ADDRESS_REFUSED_LINES[addressRefused]}
      />
      {/* Always there, so a screen reader hears the warning when it comes. */}
      <div id={warningId} role="status" className="sr-only">
        {elsewhere ? ADDRESS_ELSEWHERE_LINE : null}
      </div>
      {elsewhere ? (
        // Seen only: the line above is the one that is read.
        <Banner kind="warning" role="presentation" aria-hidden="true">
          {ADDRESS_ELSEWHERE_LINE}
        </Banner>
      ) : null}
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
  const stopped =
    !downloading &&
    (models?.some((one) => one.stage.type === "failed") ?? false);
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
    await unlessLost(bridge, () => saveSpeech(bridge, props.language));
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
      await unlessLost(bridge, () => askModels(bridge, "models.download"));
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
          <DownloadFailure models={models ?? []} />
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

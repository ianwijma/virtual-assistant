import { HandWaving, HardDrives, Users } from "@heem/assets/icons";
import type {
  Bridge,
  DeviceKind,
  MessageId,
  WaitingRegistration,
} from "@heem/bridge";
import {
  deviceWords,
  EnrolmentArea,
  EnrolmentSetupStep,
  type WakeWordName,
  wakeWordNames,
} from "@heem/screens";
import {
  Backdrop,
  Banner,
  Chip,
  ChoiceCard,
  Field,
  List,
  Loader,
  RadioGroup,
  Row,
  Select,
  SetupTop,
} from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { connectServer } from "../chat/conversation";
import { enrolmentAppOf } from "../enrolment/enrolmentApp";
import { usePlatform } from "../platform/PlatformProvider";
import { workingKeys } from "../settings/commandKeys";
import { MicrophoneSetting } from "../settings/MicrophoneSetting";
import { useCommandKeysStatus } from "../settings/useCommandKeys";
import { DevicePane } from "./DevicePane";
import { deviceForm } from "./device-form";
import { InvitePane, JoinPane, type JoinWay } from "./JoinPanes";
import { createOwnServer } from "./ownServer";
import { PairingScreen } from "./PairingScreen";
import { SetupPane } from "./Pane";
import { sendInvite } from "./pairing";
import {
  ADDRESS_HINT,
  CONNECT_PROBLEMS,
  readServerAddress,
  UPDATE_PROBLEMS,
} from "./serverAddress";
import { canChoose, type FoundServer, firstChoosable } from "./serverSearch";
import { useWalk, walkVariant } from "./useWalk";
import { readVoiceState, showsVoiceStep } from "./voiceStep";

// English is the only language at first.
const LANGUAGES = [{ value: "en", label: "English" }];

/** How long the voice step after a restart waits for home. */
const HOME_WAIT_MS = 15_000;

// Longer than the core takes to give up on an address that does not answer.
const ANSWER_WITHIN_MS = 15_000;

type Pane =
  | "welcome"
  | "server"
  | "kind"
  | "join"
  | "invite"
  | "signin"
  | "device"
  | "voice"
  | "recording"
  // The set-up is over and the app has opened: nothing stays mounted.
  | "finished";

/** The panes that a device goes through, with one dot for each. */
function panesOf({
  hasOwnServer,
  hasVoiceStep,
  joinWay,
}: {
  hasOwnServer: boolean;
  hasVoiceStep: boolean;
  /** How it joins without an email address. None: a person signs in. */
  joinWay: JoinWay | undefined;
}): Pane[] {
  return [
    "welcome",
    ...(hasOwnServer ? [] : (["server"] as const)),
    "kind",
    ...(joinWay === undefined
      ? (["signin"] as const)
      : joinWay === "invite"
        ? (["join", "invite"] as const)
        : (["join"] as const)),
    "device",
    ...(hasVoiceStep ? (["voice"] as const) : []),
  ];
}

/**
 * The panes of setting up a device, one after the other. A person's own device
 * ends with the voice step (offer, then the recording), unless the server has
 * the voice already.
 */
export function SetupScreen(props: {
  bridge: Bridge;
  walk: boolean;
  /**
   * The person has just paired this device, and the app cleared itself for
   * them: only the voice step is left.
   */
  onlyVoiceStep?: boolean;
  /** Home has signed this device in: that step can begin. */
  signedIn?: boolean;
  /**
   * The voice step shows, or home has the voice already. It is offered once,
   * also when the app closes now.
   */
  onVoiceStepDone?: () => void;
  /**
   * An admin has to approve this device. The page keeps `registration`, shows
   * the waiting in place of the set-up, and announces the device again.
   * `steps` is the number of dots. Without it the set-up shows the waiting.
   */
  onWaiting?: (registration: WaitingRegistration, steps: number) => void;
  /** The set-up is over: the app opens. */
  onFinished: () => void;
}) {
  const { walk, onlyVoiceStep, signedIn, onWaiting, onFinished } = props;
  const { isPhoneApp, commandKeys, enrolment, microphone, ...platform } =
    usePlatform();
  const [ownServer] = useState(() =>
    platform.hasOwnServer && !platform.watchServers
      ? createOwnServer(props.bridge)
      : undefined,
  );
  useEffect(() => ownServer?.follow(), [ownServer]);
  const bridge = ownServer?.bridge ?? props.bridge;
  // The last pane names the launcher's.
  const launcherKeys = workingKeys(
    useCommandKeysStatus(commandKeys),
    "open_launcher",
  );
  // Every device is asked whose it is (decision 2180).
  const form = deviceForm();
  const isWebApp = platform.registrationForm() === "web_app";
  const [pane, setPane] = useState<Pane>("welcome");
  const [language, setLanguage] = useState("en");
  const [serverAddress, setServerAddress] = useState("");
  // The key fingerprint of a server chosen from the found ones. It stays with
  // its address through retries; a typed address has none.
  const [serverFingerprint, setServerFingerprint] = useState<
    string | undefined
  >();
  const chooseServer = useCallback((address: string, fingerprint: string) => {
    setServerAddress(address);
    setServerFingerprint(fingerprint);
  }, []);
  const typeAddress = useCallback((address: string) => {
    setServerAddress(address);
    setServerFingerprint(undefined);
  }, []);
  // The household walk chooses a household device.
  const [kind, setKind] = useState<DeviceKind>(
    walkVariant === "household" ? "household" : "personal",
  );
  // A household device in a browser gives no email address (decision 2660).
  const [joinWay, setJoinWay] = useState<JoinWay>("ask");
  const [inviteCode, setInviteCode] = useState("");
  const joinsAs = isWebApp && kind === "household" ? joinWay : undefined;
  const panes = panesOf({
    hasOwnServer: ownServer !== undefined,
    // The installed apps show its dot always.
    hasVoiceStep: !ownServer || (kind === "personal" && !!enrolment),
    joinWay: joinsAs,
  });
  const steps = panes.length;
  const go = (by: 1 | -1) =>
    setPane(panes[panes.indexOf(pane) + by] ?? "welcome");
  const goBack = () => go(-1);
  const goOn = () => go(1);
  // The connection on which the server took the invite.
  const inviteConnection = useRef<number>(undefined);
  const giveInvite = async () => {
    const connection = await ownServer?.connection();
    await sendInvite(bridge, inviteCode);
    inviteConnection.current = connection;
  };
  // A new connection knows nothing of the invite: send it again.
  const inviteAgain = async () => {
    if ((await ownServer?.connection()) !== inviteConnection.current)
      await giveInvite();
  };
  // The device was granted, or only the voice step was left.
  const handled = useRef(false);
  const [signInProblem, setSignInProblem] = useState("");
  // Nor of a code, which works once: the person signs in again.
  useEffect(() => {
    if (!ownServer || pane !== "device" || kind !== "personal") return;
    return ownServer.bridge.on("session.connect_failed", () => {
      // Signed in already: only the state of the voice is still waited for.
      if (handled.current) return;
      setSignInProblem(
        "The connection to the server was lost. Sign in once more.",
      );
      setPane("signin");
    });
  }, [ownServer, pane, kind]);
  const [email, setEmail] = useState(walk ? "alex@example.com" : "");
  // Why the server cannot be joined. Shown on the server pane.
  const [connectProblem, setConnectProblem] = useState("");
  const connectId = useRef<MessageId | null>(null);
  // The server pane waits for the server's answer before the next pane opens.
  const [checking, setChecking] = useState(false);
  const stopChecking = useCallback((problem: string) => {
    setChecking(false);
    setConnectProblem(problem);
  }, []);
  const [wakeWords, setWakeWords] = useState<WakeWordName[]>([]);
  // The app opens; the voice pane (and its enrolment) is unmounted.
  const finish = useCallback(() => {
    setPane("finished");
    onFinished();
  }, [onFinished]);

  // A failed or dropped connection answers the `session.connect`: go back to
  // the server pane, so a person can choose again.
  useEffect(
    () =>
      bridge.on("session.connect_failed", (body, envelope) => {
        if (connectId.current === null || envelope.re !== connectId.current)
          return;
        stopChecking(CONNECT_PROBLEMS[body.failure ?? "lost"]);
        setPane("server");
      }),
    [bridge, stopChecking],
  );

  // The server answers the check: it is a Heem server, or one of the two has
  // to be updated. What accepts the connection and then stays silent is no
  // Heem server.
  useEffect(() => {
    if (!checking) return;
    const giveUp = (problem: string) => {
      connectId.current = null;
      stopChecking(problem);
    };
    const stops = [
      bridge.on("session.welcome", () => {
        setChecking(false);
        setPane("kind");
      }),
      bridge.on("session.update_needed", (body) =>
        giveUp(UPDATE_PROBLEMS[body.behind]),
      ),
    ];
    const silence = setTimeout(
      () => giveUp(CONNECT_PROBLEMS.not_heem),
      ANSWER_WITHIN_MS,
    );
    return () => {
      clearTimeout(silence);
      for (const stop of stops) stop();
    };
  }, [bridge, checking, stopChecking]);

  // Another address or server is another question: the check that runs and the
  // problem of the last one no longer count.
  const forgetCheck = useCallback(() => {
    connectId.current = null;
    stopChecking("");
  }, [stopChecking]);

  // The device is registered. A person's own device then gets the voice step,
  // unless the server has the voice already, its state is not known or the
  // device cannot record it: then the app opens as before.
  const afterGranted = async () => {
    if (handled.current) return;
    handled.current = true;
    const state =
      kind === "personal" && enrolment
        ? await readVoiceState(bridge)
        : undefined;
    // Not known: a step that is left stays for the next start.
    if (state) props.onVoiceStepDone?.();
    if (!showsVoiceStep(kind, state)) {
      onFinished();
      return;
    }
    setWakeWords(state ? wakeWordNames(state, "all") : []);
    setPane("voice");
  };
  const afterGrantedNow = useRef(afterGranted);
  afterGrantedNow.current = afterGranted;

  // Paired before the restart: the voice step comes once home is back. A home
  // that stays away does not hold the app up: the step then comes at the next
  // start.
  useEffect(() => {
    if (!onlyVoiceStep) return;
    const goOn = () => void afterGrantedNow.current();
    if (signedIn) return goOn();
    const late = setTimeout(goOn, HOME_WAIT_MS);
    return () => clearTimeout(late);
  }, [onlyVoiceStep, signedIn]);

  if (onlyVoiceStep && pane === "welcome") {
    return (
      <Backdrop className="flex min-h-screen flex-col">
        <SetupTop stepCount={steps} step={steps - 1} />
        <div className="flex flex-1 items-center justify-center gap-2 text-text-2">
          <Loader /> Connecting to your home
        </div>
      </Backdrop>
    );
  }

  if (pane === "welcome") {
    return (
      <Welcome
        steps={steps}
        language={language}
        onLanguageChange={setLanguage}
        walk={walk}
        onContinue={goOn}
      />
    );
  }
  if (pane === "server") {
    return (
      <ServerPane
        steps={steps}
        walk={walk}
        address={serverAddress}
        fingerprint={serverFingerprint}
        onChoose={(address, fingerprint) => {
          forgetCheck();
          chooseServer(address, fingerprint);
        }}
        onAddressChange={(address) => {
          forgetCheck();
          typeAddress(address);
        }}
        problem={connectProblem}
        checking={checking}
        onBack={() => {
          forgetCheck();
          setPane("welcome");
        }}
        onContinue={() => {
          // An address from the list is as the server announced it.
          const address = serverFingerprint
            ? serverAddress
            : readServerAddress(serverAddress);
          if (address === undefined) {
            setConnectProblem(CONNECT_PROBLEMS.address_invalid);
            return;
          }
          // Tell the core which server to join. A typed address has no
          // fingerprint: it trusts the key of the first connection.
          setServerAddress(address);
          setConnectProblem("");
          setChecking(true);
          connectId.current = connectServer(bridge, {
            address,
            ...(serverFingerprint
              ? { server_key_fingerprint: serverFingerprint }
              : {}),
          });
        }}
      />
    );
  }
  if (pane === "kind") {
    return (
      <KindPane
        step={panes.indexOf("kind")}
        steps={steps}
        walk={walk}
        kind={kind}
        device={deviceWords[form]}
        hasSharedBrowserNote={isWebApp}
        onKindChange={setKind}
        onBack={goBack}
        onContinue={goOn}
      />
    );
  }
  if (pane === "join") {
    return (
      <JoinPane
        step={panes.indexOf("join")}
        steps={steps}
        way={joinWay}
        onWayChange={setJoinWay}
        onBack={goBack}
        onContinue={() => {
          // The server would count the invite that it took on this connection.
          if (joinWay === "ask" && inviteConnection.current !== undefined) {
            inviteConnection.current = undefined;
            ownServer?.connectAnew();
          }
          goOn();
        }}
      />
    );
  }
  if (pane === "invite") {
    return (
      <InvitePane
        step={panes.indexOf("invite")}
        steps={steps}
        code={inviteCode}
        onCodeChange={setInviteCode}
        onBack={goBack}
        onGive={async () => {
          await giveInvite();
          goOn();
        }}
      />
    );
  }
  if (pane === "signin") {
    return (
      <PairingScreen
        bridge={bridge}
        step={panes.indexOf("signin")}
        steps={steps}
        walk={walk}
        email={email}
        onEmailChange={setEmail}
        onBack={goBack}
        onSignedIn={() => {
          setSignInProblem("");
          goOn();
        }}
        startProblem={signInProblem}
        openPage={platform.openPage}
      />
    );
  }
  if (pane === "voice") {
    return (
      <EnrolmentSetupStep
        assistantName={wakeWords[0]?.assistantName ?? "your assistant"}
        wakeWords={wakeWords}
        stepCount={steps}
        stepIndex={steps - 1}
        onStart={() => setPane("recording")}
        onNotNow={finish}
        onShowCertificate={
          enrolment?.needsCertificate?.()
            ? platform.openCertificatePage
            : undefined
        }
      />
    );
  }
  if (pane === "recording" && enrolment) {
    return (
      // The height that is in view: the button is at the bottom of it.
      <Backdrop className="flex min-h-dvh flex-col">
        <SetupTop stepCount={steps} step={steps - 1} />
        <div className="mx-auto box-border flex w-full max-w-[480px] flex-1 flex-col p-3 pb-[calc(var(--s-3)+var(--safe-bottom,0px))]">
          <EnrolmentArea
            bridge={bridge}
            recorder={enrolment.recorder}
            app={enrolmentAppOf({ isPhoneApp, ...platform })}
            startAtOnce
            onOpenSystemSettings={platform.openAppSettings}
            onShowCertificate={platform.openCertificatePage}
            microphonePicker={
              isPhoneApp || !microphone ? undefined : (
                <MicrophoneSetting api={microphone} />
              )
            }
            onDone={finish}
            onStopped={() => setPane("voice")}
            onNotNow={isWebApp ? finish : undefined}
          />
        </div>
      </Backdrop>
    );
  }
  if (pane === "finished") return null;
  return (
    <DevicePane
      bridge={bridge}
      step={panes.indexOf("device")}
      steps={steps}
      walk={walk}
      kind={kind}
      // A household device has no launcher.
      launcherKeys={kind === "personal" ? launcherKeys : undefined}
      onBack={goBack}
      onGranted={afterGranted}
      mayReadRooms={joinsAs !== "ask"}
      beforeRegister={joinsAs === "invite" ? inviteAgain : undefined}
      onWaiting={
        onWaiting && ((registration) => onWaiting(registration, steps))
      }
    />
  );
}

/** Pane one: a welcome, where the language is chosen. */
function Welcome(props: {
  steps: number;
  language: string;
  onLanguageChange: (language: string) => void;
  walk: boolean;
  onContinue: () => void;
}) {
  useWalk(props.walk, "welcome", props.onContinue);
  return (
    <SetupPane
      step={0}
      steps={props.steps}
      symbol={HandWaving}
      title="Hello"
      lead="I am your home's assistant. Let us begin."
      continueLabel="Get started"
      onContinue={props.onContinue}
    >
      <Select
        label="Language"
        options={LANGUAGES}
        value={props.language}
        onValueChange={props.onLanguageChange}
      />
    </SetupPane>
  );
}

/** Pane two: the servers found on the network, or a typed address. */
function ServerPane(props: {
  steps: number;
  walk: boolean;
  address: string;
  /** The fingerprint of the chosen found server; none for a typed address. */
  fingerprint: string | undefined;
  /** A found server is chosen: its address and fingerprint. */
  onChoose: (address: string, fingerprint: string) => void;
  /** An address is typed: it has no fingerprint. */
  onAddressChange: (address: string) => void;
  /** Why the server cannot be joined. Empty: none. */
  problem: string;
  /** The server is asked whether it can be joined. */
  checking: boolean;
  onBack: () => void;
  onContinue: () => void;
}) {
  const { walk, address, fingerprint, onChoose, onAddressChange } = props;
  const { watchServers } = usePlatform();
  const [found, setFound] = useState<FoundServer[]>([]);
  const [typing, setTyping] = useState(false);
  // No search could run: the address is typed, as it was with no result.
  const [searchFailed, setSearchFailed] = useState(!watchServers);
  const chosen = useRef({ address, fingerprint, onChoose, onAddressChange });
  chosen.current = { address, fingerprint, onChoose, onAddressChange };

  useEffect(
    () =>
      watchServers?.(
        walk,
        (servers) => {
          setFound(servers);
          const now = chosen.current;
          // A server chosen from the list that is no longer in it is
          // unchosen. A typed address (no fingerprint) stays.
          if (
            now.fingerprint &&
            !servers.some(
              (server) =>
                server.address === now.address &&
                server.fingerprint === now.fingerprint,
            )
          ) {
            now.onAddressChange("");
            return;
          }
          // Walk mode picks the first server found.
          const first = firstChoosable(servers);
          if (walk && first && now.address === "")
            now.onChoose(first.address, first.fingerprint);
        },
        () => setSearchFailed(true),
      ),
    [walk, watchServers],
  );

  const confirm = () => props.onContinue();
  useWalk(walk, address ? "chosen" : null, confirm);
  const typingAddress = typing || searchFailed;

  return (
    <SetupPane
      step={1}
      steps={props.steps}
      symbol={HardDrives}
      title="Find your home server"
      lead="Choose the server this device joins."
      onBack={props.onBack}
      continueOff={address.trim() === ""}
      waiting={props.checking}
      onContinue={confirm}
      quietLink={
        searchFailed
          ? undefined
          : {
              label: typing ? "Show the servers found" : "Type the address",
              onClick: () => setTyping(!typing),
            }
      }
    >
      {typingAddress ? (
        <Field
          label="Server address"
          hint={ADDRESS_HINT}
          message={props.problem || undefined}
          inputMode="url"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
          value={address}
          onValueChange={onAddressChange}
        />
      ) : found.length === 0 ? (
        <div className="flex items-center justify-center gap-2 text-text-2">
          <Loader /> Looking for servers
        </div>
      ) : (
        <List kind="inset">
          {found.map((server) => {
            const choosable = canChoose(server);
            return (
              <Row
                key={server.address}
                title={server.householdName}
                description={server.address}
                selected={choosable && server.address === address}
                disabled={!choosable}
                aria-disabled={!choosable || undefined}
                end={choosable ? undefined : <Chip>Needs an update</Chip>}
                onClick={() => onChoose(server.address, server.fingerprint)}
              />
            );
          })}
        </List>
      )}
      {props.problem && !typingAddress && (
        <Banner kind="error">{props.problem}</Banner>
      )}
    </SetupPane>
  );
}

/** Pane three: a personal or a household device. */
function KindPane(props: {
  step: number;
  steps: number;
  walk: boolean;
  kind: DeviceKind;
  /** What the device is called in the texts (decision 2185). */
  device: string;
  /** Others may use the same browser (decision 2661). */
  hasSharedBrowserNote: boolean;
  onKindChange: (kind: DeviceKind) => void;
  onBack: () => void;
  onContinue: () => void;
}) {
  useWalk(props.walk, "kind", props.onContinue);
  return (
    <SetupPane
      step={props.step}
      steps={props.steps}
      symbol={Users}
      title="Whose device is this?"
      lead="You can change this later."
      onBack={props.onBack}
      onContinue={props.onContinue}
    >
      <RadioGroup
        value={props.kind}
        onValueChange={(value) => props.onKindChange(value as DeviceKind)}
        aria-label="Whose device is this?"
        className="flex flex-col gap-2"
      >
        <ChoiceCard
          value="personal"
          title="Personal"
          description={`My ${props.device}. My notifications and assistants.`}
        />
        <ChoiceCard
          value="household"
          title="Household"
          description="Shared by the family. Anyone can use it."
        />
      </RadioGroup>
      {props.hasSharedBrowserNote && props.kind === "personal" ? (
        <p className="m-[0] rounded-md bg-accent/15 px-pad py-3 type-body text-text">
          Do others use this browser too? Then they can open your Heem. Sign out
          when you are done.
        </p>
      ) : null}
    </SetupPane>
  );
}

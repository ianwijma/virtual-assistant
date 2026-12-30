// The voice enrolment screens of the board, drawn from sample screens (no hook,
// no bridge). Open `enrolment.html?screen=5&app=phone&scheme=light`.
// `screen` is 1 to 18, or 3b, 4b, 13a, 13b and 14b, and for a browser 4c and 4d.
// `app` is phone, desktop or browser, which a window under 600 wide draws as a
// phone.

import { HeemIconProvider } from "@heem/assets/icons";
import {
  Backdrop,
  Character,
  PageHead,
  ReducedMotionProvider,
  Select,
  SettingsField,
} from "@heem/ui";
import { type CSSProperties, type ReactNode, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  type ClosedCards,
  type EnrolmentActions,
  type EnrolmentApp,
  EnrolmentCard,
  EnrolmentNewWakeWordCard,
  type EnrolmentScreen,
  EnrolmentSetupStep,
  EnrolmentView,
  enrolmentSentence,
  type StripStep,
  type TakeDot,
} from "../src";
import "./styles.css";

const params = new URLSearchParams(location.search);
const screenId = params.get("screen") ?? "5";
const asked = params.get("app");
const app: EnrolmentApp =
  asked === "desktop" || asked === "browser" ? asked : "phone";
const inPhoneFrame =
  app === "phone" || (app === "browser" && window.innerWidth < 600);
const dark = params.get("scheme") === "dark";

const juno = { phrase: "Hey Juno", assistantName: "Juno" };
const okayJuno = { phrase: "Okay Juno", assistantName: "Juno" };
const sentenceTwo = "Glue the sheet to the dark blue background.";
const since = new Date(2026, 2, 12, 10, 0).getTime();

const strip = (labels: string[], current: number): StripStep[] =>
  labels.map((label, position) => ({
    label,
    state:
      position < current ? "done" : position === current ? "current" : "todo",
  }));
const dotsOf = (done: number, paused = false): TakeDot[] =>
  Array.from({ length: 5 }, (_, take) =>
    take < done
      ? "done"
      : take === done
        ? paused
          ? "paused"
          : "current"
        : "todo",
  );

const oneAssistant = ["Sentences", "Wake word"];
const twoAssistants = ["Sentences", "Juno", "Bo"];

function sentenceScreen(over: {
  paused?: boolean;
  confirmStop?: boolean;
}): EnrolmentScreen {
  return {
    kind: "recording",
    strip: strip(oneAssistant, 0),
    prompt: { kind: "sentence", number: 2, total: 5, text: sentenceTwo },
    dots: dotsOf(1, over.paused),
    figure: { assistantName: "Juno", pose: "listening" },
    paused: over.paused ?? false,
    confirmStop: over.confirmStop ?? false,
  };
}

function sampleScreen(id: string): EnrolmentScreen | undefined {
  switch (id) {
    case "1":
      return { kind: "start", wakeWords: [juno], deleted: false };
    case "4":
      return {
        kind: "microphone_failed",
        reason:
          app === "phone" ? "microphone_not_allowed" : "microphone_not_found",
        assistantName: "Juno",
      };
    case "4b":
      return {
        kind: "microphone_failed",
        reason:
          app === "phone" ? "microphone_not_found" : "microphone_not_allowed",
        assistantName: "Juno",
      };
    case "4c":
    case "4d":
      return {
        kind: "microphone_failed",
        reason: id === "4c" ? "microphone_in_use" : "no_certificate",
        assistantName: "Juno",
      };
    case "5":
      return sentenceScreen({});
    case "6":
      return {
        kind: "recording",
        strip: strip(oneAssistant, 1),
        prompt: {
          kind: "wake_word",
          phrase: "Hey Juno",
          assistantName: "Juno",
          number: 3,
          total: 5,
          namesAssistant: false,
        },
        dots: dotsOf(2),
        figure: { assistantName: "Juno", pose: "listening" },
        paused: false,
        confirmStop: false,
      };
    case "7":
      return {
        kind: "recording",
        strip: strip(twoAssistants, 2),
        prompt: {
          kind: "wake_word",
          phrase: "Hey Bo",
          assistantName: "Bo",
          number: 3,
          total: 5,
          namesAssistant: true,
        },
        dots: dotsOf(2),
        figure: { assistantName: "Bo", pose: "listening" },
        paused: false,
        confirmStop: false,
      };
    case "8":
      return sentenceScreen({ paused: true });
    case "9":
      return sentenceScreen({ confirmStop: true });
    case "10":
      return {
        kind: "very_quiet",
        quiet: ["Sentence 3", "“Hey Juno”, 4 of 5"],
        fineCount: 8,
      };
    case "11":
      return { kind: "sending", assistantName: "Juno" };
    case "12":
      return { kind: "done", assistantName: "Juno" };
    case "13":
    case "13a":
      return { kind: "not_saved", why: "connection_lost" };
    case "13b":
      return { kind: "not_saved", why: "refused" };
    case "14":
      return {
        kind: "recorded",
        since,
        assistantName: "Juno",
        confirmDelete: false,
        deleteRefused: false,
      };
    case "14b":
      return {
        kind: "recorded",
        since,
        assistantName: "Juno",
        confirmDelete: false,
        deleteRefused: true,
      };
    case "15":
      return { kind: "new_wake_word", wakeWords: [okayJuno] };
    case "16":
      return { kind: "record_again", wakeWords: [juno] };
    case "17":
      return {
        kind: "recorded",
        since,
        assistantName: "Juno",
        confirmDelete: true,
        deleteRefused: false,
      };
    case "18":
      return { kind: "start", wakeWords: [juno], deleted: true };
    default:
      return undefined;
  }
}

const noop = () => {};
const actions: EnrolmentActions = {
  start: noop,
  pause: noop,
  continueRecording: noop,
  startAgain: noop,
  askStop: noop,
  keepRecording: noop,
  stop: noop,
  sendAnyway: noop,
  tryAgain: noop,
  finishDone: noop,
  recordAgain: noop,
  askDelete: noop,
  keepVoice: noop,
  deleteVoice: noop,
  openSystemSettings: noop,
  showCertificate: noop,
  back: noop,
};

const closedCards: ClosedCards = {
  isClosed: async () => false,
  close: async () => {},
  closedWakeWordPhrases: async () => [],
  closeWakeWordCard: async () => {},
};

/** A plain select that stands in for the app's microphone picker. */
function SamplePicker() {
  const [chosen, setChosen] = useState("built-in");
  return (
    <SettingsField label="Microphone" className="flex-none">
      <Select
        aria-label="Microphone"
        options={[{ value: "built-in", label: "Built-in microphone" }]}
        value={chosen}
        onValueChange={setChosen}
      />
    </SettingsField>
  );
}

// The narrow tokens of the phone frame, as on the board.
const phoneTokens = {
  "--control-h": "40px",
  "--control-h-sm": "28px",
  "--control-h-lg": "48px",
  "--row-h": "38px",
  "--pad": "12px",
  "--icon": "20px",
  "--icon-sm": "16px",
  "--type-body": "400 13px/18px var(--font-sans)",
  "--type-body-strong": "600 13px/18px var(--font-sans)",
  "--type-label": "500 12px/16px var(--font-sans)",
  "--type-heading": "600 15px/20px var(--font-sans)",
  "--type-title": "600 19px/24px var(--font-sans)",
  "--type-display": "600 22px/28px var(--font-sans)",
  "--type-caption": "500 9px/12px var(--font-sans)",
} as CSSProperties;

function PhoneFrame({
  children,
  padded = true,
}: {
  children: ReactNode;
  padded?: boolean;
}) {
  return (
    <Backdrop
      data-testid="frame"
      className="relative flex flex-none flex-col overflow-hidden rounded-[32px] border border-line border-solid"
      style={{ width: 300, height: 650, ...phoneTokens }}
    >
      <div
        className={`relative flex min-h-0 flex-1 flex-col ${padded ? "p-3 pt-6" : ""}`}
      >
        {children}
      </div>
    </Backdrop>
  );
}

function DesktopFrame({
  children,
  padded = true,
  title,
}: {
  children: ReactNode;
  padded?: boolean;
  title?: EnrolmentScreen;
}) {
  return (
    <Backdrop
      data-testid="frame"
      className="compact relative flex flex-none flex-col overflow-hidden rounded-[14px] border border-line border-solid"
      style={{ width: 900, height: 650 }}
    >
      <div
        className={`relative flex min-h-0 flex-1 flex-col ${padded ? "gap-3 bg-surface p-4" : ""}`}
      >
        {padded ? (
          <PageHead
            path={["Settings", "Voice", "Your voice"]}
            title="Your voice"
            sentence={title ? enrolmentSentence(title) : undefined}
          />
        ) : null}
        {padded ? <div className="min-h-0 flex-1">{children}</div> : children}
      </div>
    </Backdrop>
  );
}

function Frame({
  children,
  screen,
}: {
  children: ReactNode;
  screen?: EnrolmentScreen;
}) {
  return inPhoneFrame ? (
    <PhoneFrame>{children}</PhoneFrame>
  ) : (
    <DesktopFrame title={screen}>{children}</DesktopFrame>
  );
}

function Demo() {
  let body: ReactNode;
  if (screenId === "2") {
    const setup = (
      <EnrolmentSetupStep
        assistantName="Juno"
        wakeWords={[juno]}
        stepCount={6}
        stepIndex={5}
        onStart={noop}
        onNotNow={noop}
        onBack={noop}
      />
    );
    body =
      app === "phone" ? (
        <Backdrop
          data-testid="frame"
          className="relative flex flex-none flex-col overflow-hidden rounded-[32px] border border-line border-solid"
          style={{ width: 300, height: 650, ...phoneTokens }}
        >
          {setup}
        </Backdrop>
      ) : (
        <Backdrop
          data-testid="frame"
          className="compact relative flex flex-none flex-col overflow-hidden rounded-[14px] border border-line border-solid"
          style={{ width: 900, height: 650 }}
        >
          {setup}
        </Backdrop>
      );
  } else if (screenId === "3") {
    const card = (
      <div className="flex flex-1 flex-col items-center justify-start gap-4 pt-2">
        <Character size={app === "phone" ? 80 : 130} />
        <EnrolmentCard
          app={app}
          closedCards={closedCards}
          voiceRecorded={false}
          onRecord={noop}
        />
      </div>
    );
    body =
      app === "phone" ? (
        <PhoneFrame>{card}</PhoneFrame>
      ) : (
        <DesktopFrame padded={false}>{card}</DesktopFrame>
      );
  } else if (screenId === "3b") {
    const card = (
      <div className="flex flex-1 flex-col items-center justify-start gap-4 pt-2">
        <Character size={app === "phone" ? 80 : 130} />
        <EnrolmentNewWakeWordCard
          app={app}
          closedCards={closedCards}
          newWakeWords={[okayJuno]}
          onRecord={noop}
        />
      </div>
    );
    body =
      app === "phone" ? (
        <PhoneFrame>{card}</PhoneFrame>
      ) : (
        <DesktopFrame padded={false}>{card}</DesktopFrame>
      );
  } else {
    const screen = sampleScreen(screenId);
    body = screen ? (
      <Frame screen={screen}>
        <EnrolmentView
          screen={screen}
          actions={actions}
          app={app}
          level={-10}
          microphonePicker={app === "browser" ? undefined : <SamplePicker />}
        />
      </Frame>
    ) : (
      <p>Unknown screen {screenId}</p>
    );
  }
  return (
    <div
      className={`${dark ? "dark" : "light"} accent-tide w-max bg-bg p-4 text-text`}
    >
      <HeemIconProvider>
        <ReducedMotionProvider reduced>{body}</ReducedMotionProvider>
      </HeemIconProvider>
    </div>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Demo />);

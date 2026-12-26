// Development only: designs of the assistant's own window, from the real
// components and stills of the figure, for pictures. Open
// /src/assistantWindow/preview/preview.html on the client's dev server.
import {
  ArrowsInSimple,
  ArrowsOutSimple,
  HeemIconProvider,
  Microphone,
  Minus,
  PhoneDisconnect,
  X,
} from "@heem/assets/icons";
import {
  Backdrop,
  CallHeader,
  CallStateLine,
  Choice,
  type ConversationEntry,
  Glass,
  RadioGroup,
  ReducedMotionProvider,
  RoundButton,
  RoundButtonRow,
  Setting,
  SettingsGroup,
  StageColumn,
  Toggle,
} from "@heem/ui";
import { type ReactNode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import face from "../../../../../docs/design/visual/components/screens/figure/butterfly-face.webp";
import listening from "../../../../../docs/design/visual/components/screens/figure/butterfly-listening.webp";
import trayIcon from "../../../src-tauri/icons/tray.png";
import "../../styles.css";

const assistantName = "Juno";

function Figure({ height }: { height: number }) {
  return <img src={listening} alt="" style={{ height, display: "block" }} />;
}

function WindowButtons({ large }: { large?: boolean }) {
  return (
    <div className="flex flex-none items-center gap-1">
      <RoundButton size="small" icon={<Minus />} aria-label="Only the bar" />
      <RoundButton
        size="small"
        icon={large ? <ArrowsInSimple /> : <ArrowsOutSimple />}
        aria-label={large ? "Smaller, without the chat" : "Larger, with chat"}
      />
      <RoundButton size="small" icon={<X />} aria-label="Close" />
    </div>
  );
}

/** A: an upright card, the call screen in small. */
function UprightCard() {
  return (
    <Backdrop className="flex h-[380px] w-[300px] flex-col overflow-hidden rounded-xl shadow-[var(--shadow-3)]">
      <div className="flex flex-none items-start justify-between p-3">
        <CallHeader wide name={assistantName} state="listening" time="00:08" />
        <WindowButtons />
      </div>
      <div className="flex min-h-[0] flex-1 items-center justify-center">
        <Figure height={216} />
      </div>
      <RoundButtonRow className="flex-none pb-4">
        <RoundButton icon={<Microphone />} caption="Mute" />
        <RoundButton kind="end" icon={<PhoneDisconnect />} caption="End" />
      </RoundButtonRow>
    </Backdrop>
  );
}

/** B: no window to see: the figure stands on the desktop, a pill under it. */
function OnTheDesktop() {
  return (
    <div className="flex w-[300px] flex-col items-center gap-3">
      <Figure height={270} />
      <Glass
        fallback="no-blur"
        className="flex items-center gap-3 rounded-full! py-2 pr-2 pl-5"
      >
        <span className="flex flex-col">
          <span className="type-body-strong text-text">{assistantName}</span>
          <CallStateLine state="listening" />
        </span>
        <span className="flex items-center gap-1">
          <RoundButton size="small" icon={<Microphone />} aria-label="Mute" />
          <RoundButton
            size="small"
            icon={<ArrowsOutSimple />}
            aria-label="Larger, with the chat"
          />
          <RoundButton
            size="small"
            kind="end"
            icon={<PhoneDisconnect />}
            aria-label="End"
          />
        </span>
      </Glass>
    </div>
  );
}

/** C: a low, wide card: the figure on the left, the words on the right. */
function LyingCard() {
  return (
    <Backdrop className="flex h-[184px] w-[420px] overflow-hidden rounded-xl shadow-[var(--shadow-3)]">
      <div className="flex w-[180px] flex-none items-center justify-center pl-2">
        <Figure height={152} />
      </div>
      <div className="flex min-w-[0] flex-1 flex-col justify-between p-3">
        <div className="flex items-start justify-between">
          <CallHeader wide name={assistantName} state="speaking" />
          <WindowButtons />
        </div>
        <p className="m-0 line-clamp-2 type-body text-text">
          The pasta has four minutes left. Shall I tell you when it is done?
        </p>
        <div className="flex gap-2">
          <RoundButton size="small" icon={<Microphone />} aria-label="Mute" />
          <RoundButton
            size="small"
            kind="end"
            icon={<PhoneDisconnect />}
            aria-label="End"
          />
        </div>
      </div>
    </Backdrop>
  );
}

/** The bar: the face, the name and state, or the words said, and two buttons. */
function Bar({ words }: { words?: string }) {
  return (
    <Backdrop
      className={`flex h-[56px] items-center gap-3 overflow-hidden rounded-full pr-3 pl-1 shadow-[var(--shadow-3)] ${words ? "w-[420px]" : "w-[264px]"}`}
    >
      <img
        src={face}
        alt=""
        className="size-[48px] flex-none rounded-full bg-accent-soft"
      />
      <span className="flex min-w-[0] flex-1 flex-col">
        <span className="type-body-strong text-text">{assistantName}</span>
        {words ? (
          <span className="truncate type-label text-text-2">{words}</span>
        ) : (
          <CallStateLine state="listening" />
        )}
      </span>
      <span className="flex flex-none gap-1">
        <RoundButton size="small" icon={<Microphone />} aria-label="Mute" />
        <RoundButton size="small" icon={<X />} aria-label="Close" />
      </span>
    </Backdrop>
  );
}

const entries: ConversationEntry[] = [
  { kind: "message", id: "1", side: "me", text: "How long for the pasta?" },
  {
    kind: "message",
    id: "2",
    side: "assistant",
    text: "Four minutes left. Shall I tell you when it is done?",
  },
  { kind: "message", id: "3", side: "me", text: "Yes please" },
];
const chatBar = { placeholder: `Message ${assistantName}` };

function Controls() {
  return (
    <RoundButtonRow className="flex-none pb-4">
      <RoundButton icon={<Microphone />} caption="Mute" />
      <RoundButton kind="end" icon={<PhoneDisconnect />} caption="End" />
    </RoundButtonRow>
  );
}

function LargeChatRight() {
  return (
    <Backdrop className="relative flex h-[440px] w-[680px] overflow-hidden rounded-xl shadow-[var(--shadow-3)]">
      <div className="flex min-w-[0] flex-1 flex-col">
        <div className="flex-none p-3">
          <CallHeader
            wide
            name={assistantName}
            state="listening"
            time="00:08"
          />
        </div>
        <div className="flex min-h-[0] flex-1 items-center justify-center">
          <Figure height={250} />
        </div>
        <Controls />
      </div>
      <div className="flex w-[320px] flex-none flex-col gap-2 p-3">
        <div className="flex flex-none justify-end">
          <WindowButtons large />
        </div>
        <StageColumn
          className="flex-1"
          conversation={{ entries }}
          chatBar={chatBar}
        />
      </div>
    </Backdrop>
  );
}

function LargeChatUnder() {
  return (
    <Backdrop className="flex h-[600px] w-[400px] flex-col overflow-hidden rounded-xl shadow-[var(--shadow-3)]">
      <div className="flex flex-none items-start justify-between p-3">
        <CallHeader wide name={assistantName} state="listening" time="00:08" />
        <WindowButtons large />
      </div>
      <div className="flex flex-none justify-center pb-3">
        <Figure height={170} />
      </div>
      <Controls />
      <div className="flex min-h-[0] flex-1 flex-col p-3 pt-[0px]">
        <StageColumn
          className="flex-1"
          conversation={{ entries }}
          chatBar={chatBar}
        />
      </div>
    </Backdrop>
  );
}

/** The top right of a desktop, with its panel and the tray icon. */
function DesktopCorner({ sign }: { sign: "bar" | "tray" }) {
  return (
    <div className="relative h-[190px] w-[480px] overflow-hidden rounded-lg border border-solid border-line">
      <div className="flex h-[32px] items-center justify-end gap-3 bg-[#16181d] px-3 text-[13px] text-[#ffffff]">
        <span
          className={`grid size-[24px] place-items-center rounded-full ${sign === "tray" ? "bg-accent" : ""}`}
        >
          <img
            src={trayIcon}
            alt=""
            className={`size-[18px] ${sign === "tray" ? "brightness-200" : ""}`}
          />
        </span>
        <span>12:41</span>
      </div>
      {sign === "bar" ? (
        <div className="absolute top-[44px] right-3">
          <Bar />
        </div>
      ) : null}
    </div>
  );
}

function ClosingChoices() {
  return (
    <SettingsGroup
      heading="Assistant window"
      sentence="When you close the window during a conversation"
    >
      <RadioGroup defaultValue="bar" slide={false}>
        <Choice
          value="bar"
          title="Show the bar"
          description="The conversation goes on in a small bar."
        />
        <Choice
          value="goes_on"
          title="Close, and keep talking"
          description="No window. The conversation goes on until you end it."
        />
        <Choice
          value="ends"
          title="End the conversation"
          description="Closing the window hangs up."
        />
      </RadioGroup>
    </SettingsGroup>
  );
}

function ClosingSetting() {
  return (
    <div className="w-[520px] rounded-xl bg-bg p-5">
      <ClosingChoices />
    </div>
  );
}

/** At rest: no conversation is on. One button starts it. */
function RestingBar() {
  return (
    <Backdrop className="flex h-[56px] w-[264px] items-center gap-3 overflow-hidden rounded-full pr-3 pl-1 shadow-[var(--shadow-3)]">
      <img
        src={face}
        alt=""
        className="size-[48px] flex-none rounded-full bg-accent-soft"
      />
      <span className="flex min-w-[0] flex-1 flex-col">
        <span className="type-body-strong text-text">{assistantName}</span>
        <CallStateLine state="ready" />
      </span>
      <span className="flex flex-none gap-1">
        <RoundButton
          size="small"
          kind="primary"
          icon={<Microphone />}
          aria-label="Start a conversation"
        />
        <RoundButton size="small" icon={<X />} aria-label="Close" />
      </span>
    </Backdrop>
  );
}

function RestingCard() {
  return (
    <Backdrop className="flex h-[380px] w-[300px] flex-col overflow-hidden rounded-xl shadow-[var(--shadow-3)]">
      <div className="flex flex-none items-start justify-between p-3">
        <CallHeader wide name={assistantName} state="ready" />
        <WindowButtons />
      </div>
      <div className="flex min-h-[0] flex-1 items-center justify-center">
        <Figure height={216} />
      </div>
      <div className="flex h-[74px] flex-none justify-center pt-2">
        <RoundButton kind="wide" icon={<Microphone />}>
          Start a conversation
        </RoundButton>
      </div>
    </Backdrop>
  );
}

function AllSettings() {
  const [bar, setBar] = useState(true);
  return (
    <div className="flex w-[560px] flex-col gap-5 rounded-xl bg-bg p-5">
      <ClosingChoices />
      <SettingsGroup heading="Stay on top of other windows">
        <Setting title="The bar">
          <Toggle checked={bar} onCheckedChange={setBar} aria-label="The bar" />
        </Setting>
        <Setting title="The small window">
          <Toggle aria-label="The small window" />
        </Setting>
        <Setting title="The large window">
          <Toggle aria-label="The large window" />
        </Setting>
      </SettingsGroup>
      <SettingsGroup heading="More">
        <Setting
          title="Words in the bar"
          description="Show what the assistant says in the bar."
        >
          <Toggle aria-label="Words in the bar" />
        </Setting>
        <Setting
          title="Start when you log in"
          description="Heem starts in the tray, without a window."
        >
          <Toggle defaultChecked aria-label="Start when you log in" />
        </Setting>
      </SettingsGroup>
    </div>
  );
}

type Design = { name: string; about: string; window: ReactNode };
type Question = { title: string; height: number; designs: Design[] };

const questions: Record<string, Question> = {
  small: {
    title: "Question 1 of 6: which small window?",
    height: 420,
    designs: [
      {
        name: "A. Upright card",
        about: "The call screen in small",
        window: <UprightCard />,
      },
      {
        name: "B. On the desktop",
        about: "No window, only the figure and a pill",
        window: <OnTheDesktop />,
      },
      {
        name: "C. Low card",
        about: "The figure left, its words right",
        window: <LyingCard />,
      },
    ],
  },
  bar: {
    title: "Round 2, question 1 of 7: which bar?",
    height: 110,
    designs: [
      {
        name: "A. Name and state",
        about: "Short: what it is doing",
        window: <Bar />,
      },
      {
        name: "B. With its words",
        about: "Longer: what it says now",
        window: (
          <Bar words="Four minutes left. Shall I tell you when it is done?" />
        ),
      },
    ],
  },
  large: {
    title: "Round 2, question 2 of 7: which large window?",
    height: 640,
    designs: [
      {
        name: "A. Chat on the right",
        about: "Wide, as you described it",
        window: <LargeChatRight />,
      },
      {
        name: "B. Chat under",
        about: "Tall and narrow",
        window: <LargeChatUnder />,
      },
    ],
  },
  sign: {
    title: "Round 2, question 3 of 7: it hears you, window closed",
    height: 230,
    designs: [
      {
        name: "A. The bar appears",
        about: "Top right, gone when it is done",
        window: <DesktopCorner sign="bar" />,
      },
      {
        name: "B. Tray icon only",
        about: "The icon lights up",
        window: <DesktopCorner sign="tray" />,
      },
    ],
  },
  closing: {
    title: "Round 2, question 4 of 7: the new settings group",
    height: 290,
    designs: [
      {
        name: "Assistant window",
        about: "A group of its own in the settings",
        window: <ClosingSetting />,
      },
    ],
  },
  resting: {
    title: "Round 3, question 1 of 4: the window at rest",
    height: 420,
    designs: [
      {
        name: "The bar",
        about: "The blue button starts a conversation",
        window: <RestingBar />,
      },
      {
        name: "The small window",
        about: "The button says what it does",
        window: <RestingCard />,
      },
    ],
  },
  settings: {
    title: "Round 3, question 2 of 4: all settings of the window",
    height: 620,
    designs: [
      {
        name: "Assistant window",
        about: "Your choices, with their defaults",
        window: <AllSettings />,
      },
    ],
  },
};

// ------------------------------------------------- the film of the sizes

const filmSizes = [
  { width: 264, height: 56, window: <Bar /> },
  { width: 300, height: 380, window: <UprightCard /> },
  { width: 680, height: 440, window: <LargeChatRight /> },
];
const growSeconds = 0.42;
const holdSeconds = 1;

/** Where the film is: the size it comes from, and how far to the next. */
function filmPlace(seconds: number, grows: boolean) {
  const step = growSeconds + holdSeconds;
  const from = Math.min(Math.floor(seconds / step), filmSizes.length - 1);
  if (from === filmSizes.length - 1) return { from, part: 0 };
  const since = seconds - from * step - holdSeconds;
  if (since <= 0) return { from, part: 0 };
  if (!grows) return { from, part: 1 };
  const x = Math.min(since / growSeconds, 1);
  return { from, part: 1 - (1 - x) ** 3 };
}

function FilmWindow({ seconds, grows }: { seconds: number; grows: boolean }) {
  const { from, part } = filmPlace(seconds, grows);
  const now = filmSizes[from];
  const next = filmSizes[Math.min(from + 1, filmSizes.length - 1)];
  if (!now || !next) return null;
  const between = (a: number, b: number) => a + (b - a) * part;
  return (
    <div className="relative h-[460px] w-[690px]">
      <div
        className="absolute top-[0px] right-[0px] overflow-hidden rounded-[28px] shadow-[var(--shadow-3)]"
        style={{
          width: between(now.width, next.width),
          height: between(now.height, next.height),
        }}
      >
        <div
          className="absolute top-[0px] right-[0px]"
          style={{ opacity: part === 1 ? 0 : 1 }}
        >
          {now.window}
        </div>
        <div
          className="absolute top-[0px] right-[0px]"
          style={{ opacity: part }}
        >
          {next.window}
        </div>
      </div>
    </div>
  );
}

function Film() {
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    // The picture taker moves the film, one frame at a time.
    Object.assign(window, { showFilmAt: setSeconds });
  }, []);
  return (
    <div
      className="light compact accent-tide flex w-[1440px] flex-col gap-4 p-4 text-text"
      style={{ background: wallpapers.light }}
    >
      <h1 className="m-0 text-[34px] [font-weight:600]">
        Round 3, question 3 of 4: how one size becomes the next
      </h1>
      <div className="flex justify-between">
        {[
          { name: "A. It grows", grows: true },
          { name: "B. It switches at once", grows: false },
        ].map(({ name, grows }) => (
          <div key={name} className="flex flex-col gap-3">
            <div className="text-right text-[26px] [font-weight:600]">
              {name}
            </div>
            <FilmWindow seconds={seconds} grows={grows} />
          </div>
        ))}
      </div>
    </div>
  );
}

const wallpapers = {
  light: "linear-gradient(150deg, #b9c7d3 0%, #d9d3c7 55%, #a9b8a6 100%)",
  dark: "linear-gradient(150deg, #1d2733 0%, #2f3140 55%, #1f2d2b 100%)",
};

function Preview({ question }: { question: Question }) {
  return (
    <div className="flex w-[1440px] flex-col bg-bg text-text">
      <h1 className="m-0 px-8 py-6 text-[34px] [font-weight:600]">
        {question.title}
      </h1>
      {(["light", "dark"] as const).map((scheme) => (
        <div
          key={scheme}
          className={`${scheme} compact accent-tide flex justify-around px-8 pt-6 pb-8 text-text`}
          style={{ background: wallpapers[scheme] }}
        >
          {question.designs.map((design) => (
            <div key={design.name} className="flex flex-col items-center">
              <div className="text-[26px] [font-weight:600]">{design.name}</div>
              <div className="text-[18px]">{design.about}</div>
              <div
                className="flex items-center"
                style={{ height: question.height }}
              >
                {design.window}
              </div>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

const root = document.getElementById("root");
const asked = new URLSearchParams(location.search).get("question") ?? "small";
const question = questions[asked];
if (root && (question || asked === "film")) {
  createRoot(root).render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider small>
        {question ? <Preview question={question} /> : <Film />}
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}

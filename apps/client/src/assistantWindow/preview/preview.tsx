// Development only: designs of the assistant's own window, from the real
// components and stills of the figure, for pictures. Open
// /src/assistantWindow/preview/preview.html on the client's dev server.
import {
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
  Glass,
  ReducedMotionProvider,
  RoundButton,
  RoundButtonRow,
} from "@heem/ui";
import type { ReactNode } from "react";
import { createRoot } from "react-dom/client";
import listening from "../../../../../docs/design/visual/components/screens/figure/butterfly-listening.webp";
import "../../styles.css";

const assistantName = "Juno";

function Figure({ height }: { height: number }) {
  return <img src={listening} alt="" style={{ height, display: "block" }} />;
}

function WindowButtons({ smaller = true }: { smaller?: boolean }) {
  return (
    <div className="flex flex-none items-center gap-1">
      {smaller ? (
        <RoundButton size="small" icon={<Minus />} aria-label="Only the bar" />
      ) : null}
      <RoundButton
        size="small"
        icon={<ArrowsOutSimple />}
        aria-label="Larger, with the chat"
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

const designs: { name: string; about: string; window: ReactNode }[] = [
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
];

const wallpapers = {
  light: "linear-gradient(150deg, #b9c7d3 0%, #d9d3c7 55%, #a9b8a6 100%)",
  dark: "linear-gradient(150deg, #1d2733 0%, #2f3140 55%, #1f2d2b 100%)",
};

function Preview() {
  return (
    <div className="flex w-[1440px] flex-col bg-bg text-text">
      <h1 className="m-0 px-8 py-6 text-[34px] [font-weight:600]">
        Question 1 of 6: which small window?
      </h1>
      {(["light", "dark"] as const).map((scheme) => (
        <div
          key={scheme}
          className={`${scheme} compact accent-tide grid grid-cols-3 px-8 pt-6 pb-8 text-text`}
          style={{ background: wallpapers[scheme] }}
        >
          {designs.map((design) => (
            <div key={design.name} className="flex flex-col items-center">
              <div className="text-[26px] [font-weight:600]">{design.name}</div>
              <div className="text-[18px]">{design.about}</div>
              <div className="flex h-[420px] items-center">{design.window}</div>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider small>
        <Preview />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}

// The options of the questions about refused changes, for screenshots. Open
// `refused.html?question=1` to `5`.

import { HeemIconProvider, ListChecks, Timer } from "@heem/assets/icons";
import {
  Backdrop,
  Banner,
  Button,
  Icon,
  NotificationSection,
  RefusedChange,
} from "@heem/ui";
import type { ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";

const list = <Icon icon={ListChecks} />;
const timer = <Icon icon={Timer} />;

function Milk({
  yours,
  stands = "1 litre",
  time = "2 m",
}: {
  yours: string;
  stands?: string;
  time?: string;
}) {
  return (
    <RefusedChange
      plain
      icon={list}
      recordName="Milk"
      person="Sam"
      time={time}
      yours={yours}
      stands={stands}
    />
  );
}

/** A card in the style of the refused change, for what that card cannot show yet. */
function PlainCard({
  icon,
  title,
  sentence,
  boxes = [],
  buttons,
}: {
  icon: ReactNode;
  title: string;
  sentence: string;
  boxes?: [string, string][];
  buttons: ReactNode;
}) {
  return (
    <div className="flex min-w-[0] flex-col gap-3 rounded-lg border border-line border-solid bg-control p-4">
      <div className="flex items-center gap-2">
        <span className="flex flex-none text-text-2">{icon}</span>
        <span className="type-body-strong flex-1">{title}</span>
        <span className="type-label text-text-2">2 m</span>
      </div>
      <span className="type-label text-text-2">{sentence}</span>
      {boxes.length > 0 ? (
        <div
          className={boxes.length > 1 ? "grid grid-cols-2 gap-2" : "grid gap-2"}
        >
          {boxes.map(([word, value]) => (
            <div
              key={word}
              className="flex flex-col gap-[2px] rounded-md bg-control px-3 py-2"
            >
              <span className="type-caption text-text-2 uppercase">{word}</span>
              <span className="type-body-strong text-text">{value}</span>
            </div>
          ))}
        </div>
      ) : null}
      <div className="flex gap-2">{buttons}</div>
    </div>
  );
}

const attention = (children: ReactNode) => (
  <NotificationSection title="Needs attention" attention>
    {children}
  </NotificationSection>
);

type Question = { title: string; options: [string, ReactNode][] };

const questions: Record<string, Question> = {
  1: {
    title: "You may no longer change it",
    options: [
      [
        "Card with my text",
        attention(
          <PlainCard
            icon={list}
            title="Milk was not changed"
            sentence="You may no longer change this list."
            boxes={[["Yours", "2 litres"]]}
            buttons={<Button className="flex-1">Dismiss</Button>}
          />,
        ),
      ],
      [
        "Only a line",
        <Banner
          key="line"
          kind="error"
          action={<Button size="small">Dismiss</Button>}
        >
          Milk was not changed. You may no longer change this list.
        </Banner>,
      ],
    ],
  },
  2: {
    title: "Two refused changes to one thing",
    options: [
      ["One card, newest", attention(<Milk yours="3 litres" />)],
      [
        "A card for each",
        attention(
          <>
            <Milk yours="3 litres" />
            <Milk yours="2 litres" time="9 m" />
          </>,
        ),
      ],
    ],
  },
  3: {
    title: "A refused button press, such as Pause on a timer",
    options: [
      [
        "No card",
        <div
          key="none"
          className="flex items-center gap-3 rounded-lg border border-line border-solid bg-control p-4"
        >
          <span className="flex text-text-2">{timer}</span>
          <span className="type-body-strong flex-1">Pasta</span>
          <span className="type-label text-text-2">04:32, still running</span>
        </div>,
      ],
      [
        "A card too",
        attention(
          <PlainCard
            icon={timer}
            title="Pasta was not changed"
            sentence="Sam changed it first."
            boxes={[
              ["Yours", "Paused"],
              ["Stands", "Running"],
            ]}
            buttons={
              <>
                <Button kind="primary" className="flex-1">
                  Keep Sam’s
                </Button>
                <Button className="flex-1">Use mine</Button>
              </>
            }
          />,
        ),
      ],
    ],
  },
  4: {
    title: "You changed it, Sam removed it",
    options: [
      [
        "Use mine adds it again",
        attention(<Milk yours="2 litres" stands="Removed" />),
      ],
      [
        "Only tell me",
        attention(
          <PlainCard
            icon={list}
            title="Milk was not changed"
            sentence="Sam removed it first."
            boxes={[["Yours", "2 litres"]]}
            buttons={<Button className="flex-1">Dismiss</Button>}
          />,
        ),
      ],
    ],
  },
  5: {
    title: "Refused at once, while you are connected",
    options: [
      ["The same card", attention(<Milk yours="2 litres" time="now" />)],
      [
        "A line on the page",
        <div key="page" className="flex flex-col gap-3">
          <span className="type-title">Shopping</span>
          <Banner
            kind="error"
            action={<Button size="small">Dismiss</Button>}
          >
            Milk was not changed. Sam changed it first, to 1 litre.
          </Banner>
          <div className="type-body rounded-lg border border-line border-solid bg-control p-4">
            Milk, 1 litre
          </div>
        </div>,
      ],
    ],
  },
};

const number = new URLSearchParams(location.search).get("question") ?? "1";
const question = questions[number];

createRoot(document.getElementById("root") as HTMLElement).render(
  <HeemIconProvider>
    <Backdrop className="p-6">
      <div className="flex w-[840px] flex-col gap-5" id="picture">
        <div className="flex flex-col gap-1">
          <span className="type-label text-text-2">Question {number} of 5</span>
          <span className="type-title">{question?.title}</span>
        </div>
        <div className="grid grid-cols-2 items-start gap-6">
          {question?.options.map(([name, body]) => (
            <div key={name} className="flex min-w-[0] flex-col gap-3">
              <span className="type-body-strong">{name}</span>
              {body}
            </div>
          ))}
        </div>
      </div>
    </Backdrop>
  </HeemIconProvider>,
);

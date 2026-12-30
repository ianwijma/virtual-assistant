import {
  Check,
  CloudSlash,
  MicrophoneSlash,
  Pause,
  ShieldCheck,
  Trash,
  Warning,
} from "@heem/assets/icons";
import {
  Banner,
  Button,
  Chip,
  Icon,
  IconSymbol,
  Link,
  Loader,
  PageHead,
  Row,
  RowChevron,
  Setting,
  SettingsGroup,
  SettingsLine,
  Sheet,
  SheetLayer,
  Surface,
} from "@heem/ui";
import type { ReactNode } from "react";
import { CaptionCard } from "./CaptionCard";
import {
  aboutSeconds,
  aboutSecondsNewWakeWords,
  certificateWords,
  enrolmentSentence,
  failureWords,
  firstAssistantName,
  readAndSay,
  sayNewWakeWords,
  sinceWords,
} from "./copy";
import { FigureStage } from "./FigureStage";
import { LevelMeter } from "./LevelMeter";
import { StepsStrip } from "./StepsStrip";
import {
  type EnrolmentActions,
  type EnrolmentApp,
  type EnrolmentScreen,
  type FigureOnScreen,
  type TakePrompt,
  useDrawnAsPhone,
  type WakeWordName,
} from "./screen";
import { TakeDots } from "./TakeDots";

export type EnrolmentViewProps = {
  screen: EnrolmentScreen;
  actions: EnrolmentActions;
  app: EnrolmentApp;
  /** The live sound level in dBFS. */
  level: number;
  /** Desktop only: the microphone picker, the same setting as in Sound. */
  microphonePicker?: ReactNode;
  /**
   * The assistant's whole figure, drawn by the app at `size` wide. Without it
   * the catalogue's placeholder character stands in.
   */
  figure?: (figure: FigureOnScreen, size: number) => ReactNode;
  /** The set-up in a browser: without a microphone the person can go on. */
  onNotNow?: () => void;
};

const hint = "The same setting as in Sound.";

function captionLabel(prompt: TakePrompt): string {
  if (prompt.kind === "sentence")
    return `Sentence ${prompt.number} of ${prompt.total}`;
  return prompt.namesAssistant
    ? `${prompt.assistantName}’s wake word · ${prompt.number} of ${prompt.total}`
    : `Wake word · ${prompt.number} of ${prompt.total}`;
}

const titleClass =
  "m-0 type-title tracking-[-.01em] [.compact_&]:[font:600_22px/28px_var(--font-sans)]";
const textClass = "m-0 type-body text-text-2";

/** Draws one enrolment screen for the phone or the desktop. The flow decides which one. */
export function EnrolmentView({
  screen,
  actions,
  app,
  level,
  microphonePicker,
  figure,
  onNotNow,
}: EnrolmentViewProps) {
  const phone = useDrawnAsPhone(app);
  const picker = phone ? null : microphonePicker;

  const stage = (
    assistantName: string,
    pose: FigureOnScreen["pose"],
    phoneSize: number,
    desktopSize: number,
  ) => {
    const size = phone ? phoneSize : desktopSize;
    const onScreen: FigureOnScreen = { assistantName, pose };
    const whole = figure?.(onScreen, size);
    if (whole === undefined || whole === null) {
      // The placeholder character is taller than a figure: the board draws it at 68 and 88.
      return (
        <FigureStage size={phone ? 68 : 88} listening={pose === "listening"} />
      );
    }
    return (
      <FigureStage size={size} listening={pose === "listening"}>
        {whole}
      </FigureStage>
    );
  };

  /** The buttons: stacked and block on the phone, one row on the desktop. */
  const buttons = (
    rows: {
      key: string;
      label: string;
      onClick: () => void;
      kind?: "primary" | "quiet" | "default";
      icon?: ReactNode;
    }[],
    centred = false,
  ) => (
    <div
      className={
        phone
          ? "flex flex-none flex-col gap-2"
          : `flex flex-none gap-2 ${centred ? "justify-center" : "justify-start"}`
      }
    >
      {rows.map((row) => (
        <Button
          key={row.key}
          size="large"
          kind={row.kind ?? "default"}
          block={phone}
          icon={row.icon}
          onClick={row.onClick}
        >
          {row.label}
        </Button>
      ))}
    </div>
  );

  const spacer = <span className="min-h-0 flex-1" />;

  const centre = (children: ReactNode) => (
    <div className="flex flex-1 flex-col items-center justify-center gap-3 text-center">
      {children}
    </div>
  );

  const notice = (icon: ReactNode, words: string) => (
    <Surface className="flex flex-none items-start gap-2 px-3 py-2 type-label">
      {icon}
      <span>{words}</span>
    </Surface>
  );

  const phoneSentence = () => {
    const sentence = enrolmentSentence(screen);
    return phone && sentence ? (
      <PageHead narrow title="Your voice" sentence={sentence} />
    ) : null;
  };

  const whatItTakes = (wakeWords: WakeWordName[]) => (
    <SettingsGroup heading="What it takes">
      <Setting
        title={`About ${aboutSeconds(wakeWords.length)} seconds`}
        description={readAndSay(wakeWords)}
      />
      <Setting
        title="Stays on your home server"
        description="Your recording goes nowhere else."
      />
    </SettingsGroup>
  );

  const microphoneGroup = () =>
    picker ? (
      <SettingsGroup heading="Microphone">
        <SettingsLine>
          {picker}
          <span className="type-caption tracking-[0]! text-text-2">{hint}</span>
        </SettingsLine>
      </SettingsGroup>
    ) : null;

  const root = (children: ReactNode) => (
    <div
      // Not positioned: a sheet fills the page the app puts this area in. It
      // grows with a page that has only a least height, where `h-full` is none.
      className={`flex h-full flex-1 flex-col ${phone ? "gap-2" : "gap-3"} [&>*]:min-w-0`}
    >
      {children}
    </div>
  );

  switch (screen.kind) {
    case "start":
      return root(
        <>
          {screen.deleted ? <Banner>Your voice is deleted.</Banner> : null}
          {phoneSentence()}
          {whatItTakes(screen.wakeWords)}
          {microphoneGroup()}
          {spacer}
          {buttons(
            [
              {
                key: "start",
                label: "Start",
                kind: "primary",
                onClick: actions.start,
              },
            ],
            true,
          )}
        </>,
      );

    case "microphone_failed": {
      const { reason } = screen;
      const who = screen.assistantName ?? "Your assistant";
      const words = failureWords(reason, app);
      return root(
        <>
          <Banner kind="warning">
            {reason === "microphone_not_found"
              ? "No microphone found."
              : `${who} cannot use the microphone.`}
          </Banner>
          {centre(
            <>
              <IconSymbol className="size-[56px]!">
                <Icon icon={MicrophoneSlash} />
              </IconSymbol>
              <h3 className={titleClass}>{words.title}</h3>
              <p className={textClass}>{words.text}</p>
            </>,
          )}
          {picker}
          {onNotNow ? (
            <div className="flex flex-none justify-center">
              <Link onClick={onNotNow}>Not now</Link>
            </div>
          ) : null}
          {buttons(
            // Trying again changes nothing until the page is loaded anew.
            reason === "no_certificate"
              ? [
                  {
                    key: "certificate",
                    label: certificateWords.button,
                    kind: "primary",
                    onClick: actions.showCertificate,
                  },
                ]
              : reason === "microphone_not_allowed" && app === "phone"
                ? [
                    {
                      key: "settings",
                      label: "Open settings",
                      kind: "primary",
                      onClick: actions.openSystemSettings,
                    },
                    {
                      key: "again",
                      label: "Try again",
                      onClick: actions.tryAgain,
                    },
                  ]
                : [
                    {
                      key: "again",
                      label: "Try again",
                      kind: "primary",
                      onClick: actions.tryAgain,
                    },
                  ],
          )}
        </>,
      );
    }

    case "recording": {
      const { prompt, paused } = screen;
      const second = prompt.kind === "wake_word" && prompt.namesAssistant;
      const bigText =
        prompt.kind === "sentence" ? prompt.text : `“${prompt.phrase}”`;
      const sentence = prompt.kind === "sentence";
      const figureOnStage = paused
        ? stage(screen.figure.assistantName, "idle", 110, 140)
        : second
          ? stage(screen.figure.assistantName, screen.figure.pose, 68, 88)
          : sentence
            ? stage(screen.figure.assistantName, screen.figure.pose, 120, 150)
            : stage(screen.figure.assistantName, screen.figure.pose, 130, 160);
      const middle = (
        // As high as what it holds: in a short window the page scrolls.
        <div className="flex w-full flex-1 flex-col items-center justify-evenly gap-2 text-center">
          {figureOnStage}
          {paused ? (
            <CaptionCard
              label="Paused"
              text={captionLabel(prompt)}
              small
              hint="Nothing is heard while paused."
            />
          ) : (
            <CaptionCard
              label={captionLabel(prompt)}
              text={bigText}
              small={sentence}
              hint={
                sentence ? "Read it in English, as it is written." : undefined
              }
            />
          )}
          <LevelMeter levelDbfs={level} idle={paused} />
          <TakeDots dots={screen.dots} />
        </div>
      );
      const actionRows = paused
        ? buttons([
            {
              key: "continue",
              label: "Continue",
              kind: "primary",
              onClick: actions.continueRecording,
            },
            { key: "again", label: "Start again", onClick: actions.startAgain },
            {
              key: "stop",
              label: "Stop",
              kind: "quiet",
              onClick: actions.askStop,
            },
          ])
        : buttons([
            {
              key: "pause",
              label: "Pause",
              icon: <Icon icon={Pause} />,
              onClick: actions.pause,
            },
          ]);
      return root(
        <>
          <StepsStrip steps={screen.strip} />
          {middle}
          {picker}
          {actionRows}
          {screen.confirmStop ? (
            <SheetLayer onDismiss={actions.keepRecording}>
              <Sheet kind="leave" label="Stop recording?">
                <div className="flex flex-col gap-1">
                  <span className="type-heading">Stop recording?</span>
                  <span className="type-label text-text-2">
                    Nothing is kept.
                  </span>
                </div>
                <div className="flex flex-col gap-2">
                  <Button kind="primary" block onClick={actions.keepRecording}>
                    Keep recording
                  </Button>
                  <Button block onClick={actions.stop}>
                    Stop
                  </Button>
                </div>
              </Sheet>
            </SheetLayer>
          ) : null}
        </>,
      );
    }

    case "very_quiet": {
      const many = screen.quiet.length !== 1;
      return root(
        <>
          <div className="flex flex-none flex-col items-center gap-3 pt-2 pb-3 text-center">
            <IconSymbol className="size-12!">
              <Icon icon={Warning} />
            </IconSymbol>
            <h3 className={titleClass}>
              {screen.quiet.length} {many ? "recordings are" : "recording is"}{" "}
              very quiet
            </h3>
            <p className={textClass}>
              Send them anyway, or start again and speak a little closer to the
              microphone.
            </p>
          </div>
          <Surface className="flex-none [&>*+*]:border-line [&>*+*]:border-solid [&>*+*]:border-t">
            {screen.quiet.map((name) => (
              <div key={name} className="flex items-center gap-3 px-pad py-2">
                <Icon icon={Warning} tone="warning" />
                <div className="flex-1 type-body-strong">
                  {name}
                  <span className="block type-label text-text-2 [font-weight:400]">
                    Very quiet
                  </span>
                </div>
              </div>
            ))}
          </Surface>
          {screen.fineCount > 0
            ? notice(
                <Icon icon={Check} tone="success" />,
                screen.fineCount === 1
                  ? "The other 1 recording is fine."
                  : `The other ${screen.fineCount} recordings are fine.`,
              )
            : null}
          {spacer}
          {buttons([
            {
              key: "again",
              label: "Start again",
              kind: "primary",
              onClick: actions.startAgain,
            },
            {
              key: "anyway",
              label: "Send anyway",
              onClick: actions.sendAnyway,
            },
          ])}
        </>,
      );
    }

    case "sending":
      return root(
        centre(
          <>
            {stage(screen.assistantName, "thinking", 130, 170)}
            <h3 className={titleClass}>Saving your voice</h3>
            <p className={textClass}>
              {screen.assistantName} is learning it. This takes a few seconds.
            </p>
            <Loader large label="Saving your voice" />
          </>,
        ),
      );

    case "done":
      return root(
        <>
          {centre(
            <>
              {stage(screen.assistantName, "idle", 150, 190)}
              <h3 className={titleClass}>
                {screen.assistantName} knows your voice now
              </h3>
              <p className={textClass}>
                On shared devices, your assistants can now recognise you. On
                your own phone and tablet, the wake word now works for you
                alone, and your own computer listens on after an answer.
              </p>
            </>,
          )}
          {buttons(
            [
              {
                key: "done",
                label: "Done",
                kind: "primary",
                onClick: actions.finishDone,
              },
            ],
            true,
          )}
        </>,
      );

    case "not_saved": {
      const lost = screen.why === "connection_lost";
      return root(
        <>
          {centre(
            <>
              <IconSymbol className="size-[56px]!">
                <Icon icon={lost ? CloudSlash : Warning} />
              </IconSymbol>
              <h3 className={titleClass}>Your voice was not saved</h3>
              <p className={textClass}>
                {lost
                  ? "The connection to home was lost before your recordings were sent. They are kept only while this page is open."
                  : "Home could not make your voice from these recordings. Try again."}
              </p>
            </>,
          )}
          {buttons(
            [
              {
                key: "again",
                label: "Try again",
                kind: "primary",
                onClick: actions.tryAgain,
              },
            ],
            true,
          )}
        </>,
      );
    }

    case "recorded":
      return root(
        <>
          {screen.deleteRefused ? (
            <Banner kind="warning">
              Your voice was not deleted. Try again.
            </Banner>
          ) : null}
          {phoneSentence()}
          <SettingsGroup heading="Your voice">
            <Setting title="Recorded" description={sinceWords(screen.since)} />
            <Row
              title="Record again"
              end={<RowChevron />}
              onClick={actions.recordAgain}
            />
          </SettingsGroup>
          <SettingsGroup heading="Dangerous actions">
            <Row
              danger
              wrapDescription
              leading={<Icon icon={Trash} />}
              title="Delete my voice"
              description={`${screen.assistantName} will no longer recognise you.`}
              end={<RowChevron />}
              onClick={actions.askDelete}
            />
          </SettingsGroup>
          {screen.confirmDelete ? (
            <SheetLayer onDismiss={actions.keepVoice}>
              <Sheet
                kind="card"
                title="Delete your voice?"
                onClose={actions.keepVoice}
                actions={
                  <>
                    <Button
                      size="large"
                      className="border-transparent! bg-danger! text-on-accent!"
                      onClick={actions.deleteVoice}
                    >
                      Delete
                    </Button>
                    <Button size="large" onClick={actions.keepVoice}>
                      Keep
                    </Button>
                  </>
                }
              >
                <p className="m-0 type-label text-text-2">
                  {screen.assistantName} will no longer recognise you. Your
                  recordings are removed from your home server. Your own phone
                  and tablet then answer anybody who says the wake word, and on
                  your computer the wake word stops working.
                </p>
              </Sheet>
            </SheetLayer>
          ) : null}
        </>,
      );

    case "new_wake_word": {
      const seconds = aboutSecondsNewWakeWords(screen.wakeWords.length);
      return root(
        <>
          {centre(
            <>
              {stage(firstAssistantName(screen.wakeWords), "idle", 130, 170)}
              <Chip kind="accent">New wake word</Chip>
              <h3 className={titleClass}>
                {firstAssistantName(screen.wakeWords)} has a new wake word
              </h3>
              <p className={textClass}>
                {sayNewWakeWords(screen.wakeWords)} About {seconds} seconds. The
                rest of your voice stays as it is.
              </p>
            </>,
          )}
          {picker}
          {buttons(
            [
              {
                key: "start",
                label: "Start",
                kind: "primary",
                onClick: actions.start,
              },
            ],
            true,
          )}
        </>,
      );
    }

    case "record_again":
      return root(
        <>
          {centre(
            <>
              {stage(firstAssistantName(screen.wakeWords), "idle", 120, 160)}
              <h3 className={titleClass}>Record your voice again</h3>
              <p className={textClass}>
                About {aboutSeconds(screen.wakeWords.length)} seconds.{" "}
                {readAndSay(screen.wakeWords)}
              </p>
            </>,
          )}
          {notice(
            <Icon icon={ShieldCheck} tone="success" />,
            "Your current voice stays until the new one is saved.",
          )}
          {picker}
          {buttons(
            [
              {
                key: "start",
                label: "Start",
                kind: "primary",
                onClick: actions.start,
              },
            ],
            true,
          )}
        </>,
      );
  }
}

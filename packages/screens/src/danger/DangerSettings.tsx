import { ArrowCounterClockwise, SignOut } from "@heem/assets/icons";
import type { DeviceForm } from "@heem/bridge";
import { DangerSection, Icon } from "@heem/ui";
import { useEffect, useState, useSyncExternalStore } from "react";
import type { ResetKind, ResetPress, ResetRunner } from "./resetRunner";
import {
  actionWords,
  couldNotClearBrowserWords,
  deviceWords,
  failureWords,
  needsHomeSummary,
  resetWaitingWords,
  sectionWords,
} from "./words";

export type DangerSettingsProps = ResetPress & {
  /** The app's one runner: it keeps what runs and what failed. */
  runner: ResetRunner;
  /** The actions to offer, in order. */
  actions?: readonly ResetKind[];
  /** Another summary for "Sign out". */
  signOutSummary?: string;
  /** "Sign out" is greyed, stays closed and says that it needs home. */
  signOutNeedsHome?: boolean;
  /** False while the section is out of sight: what is at rest then closes. */
  shown?: boolean;
  /** The form of a household device or a web app, for the words that name it. */
  form?: DeviceForm;
};

const icons = { reset: ArrowCounterClockwise, sign_out: SignOut };
const allActions: readonly ResetKind[] = ["reset", "sign_out"];

const summaryOf = (kind: ResetKind, signOutSummary?: string) =>
  kind === "sign_out" && signOutSummary
    ? signOutSummary
    : actionWords[kind].summary;

/** The words a search of the settings finds the section by. */
export function dangerSearchTexts({
  actions = allActions,
  signOutSummary,
}: Pick<DangerSettingsProps, "actions" | "signOutSummary">): string[] {
  return [
    sectionWords.heading,
    ...actions.flatMap((kind) => [
      actionWords[kind].title,
      summaryOf(kind, signOutSummary),
    ]),
  ];
}

/** The section "Dangerous actions" of the settings, with what its rows do. */
export function DangerSettings({
  runner,
  actions = allActions,
  signOutSummary,
  signOutNeedsHome,
  shown = true,
  deviceId,
  signedIn,
  adminConfirms,
  form,
}: DangerSettingsProps) {
  const { working, failed, waiting } = useSyncExternalStore(
    runner.subscribe,
    runner.getSnapshot,
  );
  const [chosenId, setChosenId] = useState<string | null>(null);
  // What runs or failed keeps its action open.
  const held = working ?? failed?.kind;

  useEffect(() => {
    if (!shown && !held) setChosenId(null);
  }, [shown, held]);

  return (
    <DangerSection
      heading={sectionWords.heading}
      sentence={sectionWords.sentence}
      openId={held ?? chosenId}
      onOpenChange={(next) => {
        setChosenId(next);
        runner.dismiss();
      }}
      onConfirm={(id) =>
        void runner.run(id as ResetKind, {
          deviceId,
          signedIn,
          adminConfirms,
        })
      }
      actions={actions.map((kind) => {
        const needsHome = kind === "sign_out" && signOutNeedsHome;
        // A closed row says what still goes on.
        const wordsFor = (failure: keyof typeof failureWords) => {
          if (failure === "no_answer_reset" && form)
            return resetWaitingWords(deviceWords[form]);
          if (failure === "could_not_restart" && form === "web_app")
            return couldNotClearBrowserWords;
          return failureWords[failure];
        };
        const atRest =
          waiting === kind
            ? wordsFor(kind === "reset" ? "no_answer_reset" : "no_answer")
            : summaryOf(kind, signOutSummary);
        return {
          ...actionWords[kind],
          id: kind,
          icon: <Icon icon={icons[kind]} />,
          disabled: needsHome,
          summary: needsHome ? needsHomeSummary : atRest,
          status: working === kind ? "working" : undefined,
          errorLine:
            failed?.kind === kind ? wordsFor(failed.failure) : undefined,
        };
      })}
    />
  );
}

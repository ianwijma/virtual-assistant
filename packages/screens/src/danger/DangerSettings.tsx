import { ArrowCounterClockwise, SignOut } from "@heem/assets/icons";
import { DangerSection, Icon } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import {
  type ResetDependencies,
  type ResetFailure,
  type ResetKind,
  runReset,
} from "./runReset";
import {
  actionWords,
  failureWords,
  needsHomeSummary,
  sectionWords,
} from "./words";

export type DangerSettingsProps = ResetDependencies & {
  /** The actions to offer, in order. */
  actions?: readonly ResetKind[];
  /** Another summary for "Sign out". */
  signOutSummary?: string;
  /** "Sign out" is greyed, stays closed and says that it needs home. */
  signOutNeedsHome?: boolean;
  /** Called when the server says that an admin has to confirm first. */
  onConfirmationNeeded?: () => void;
  /** False while the section is out of sight: what is at rest then closes. */
  shown?: boolean;
  /**
   * Called when an action starts to work, and when it stops without the app
   * restarting. A parent keeps the section on screen in between.
   */
  onWorkingChange?: (working: boolean) => void;
};

const icons = { reset: ArrowCounterClockwise, sign_out: SignOut };

/** The section "Dangerous actions" of the settings, with what its rows do. */
export function DangerSettings({
  actions = ["reset", "sign_out"],
  signOutSummary,
  signOutNeedsHome,
  onConfirmationNeeded,
  shown = true,
  onWorkingChange,
  ...dependencies
}: DangerSettingsProps) {
  const [openId, setOpenId] = useState<string | null>(null);
  const [working, setWorking] = useState<ResetKind>();
  const [failed, setFailed] = useState<{
    kind: ResetKind;
    failure: ResetFailure;
  }>();
  // Held outside the render, so a second press cannot start a second run.
  const running = useRef(false);
  // What is cleared at the next start, once only the restart failed.
  const restartDue = useRef<ResetKind>(undefined);
  // The actions stay as they were while one works, whatever the parent offers.
  const offered = useRef(actions);
  if (!working) offered.current = actions;

  useEffect(() => {
    if (shown || working) return;
    setOpenId(null);
    setFailed(undefined);
  }, [shown, working]);

  const run = async (kind: ResetKind) => {
    if (running.current) return;
    running.current = true;
    setWorking(kind);
    onWorkingChange?.(true);
    setFailed(undefined);
    let failure: ResetFailure | undefined;
    if (restartDue.current === kind) {
      // Everything else is done: only the restart is tried again.
      failure = await dependencies.restart().then(
        () => undefined,
        () => "could_not_restart" as const,
      );
    } else {
      failure = await runReset(kind, dependencies);
    }
    // It works until the app is gone.
    if (failure === undefined) return;
    if (failure === "could_not_restart") restartDue.current = kind;
    running.current = false;
    setWorking(undefined);
    onWorkingChange?.(false);
    setFailed({ kind, failure });
    if (failure === "confirmation_needed") onConfirmationNeeded?.();
  };

  return (
    <DangerSection
      heading={sectionWords.heading}
      sentence={sectionWords.sentence}
      openId={openId}
      onOpenChange={(next) => {
        setOpenId(next);
        setFailed(undefined);
      }}
      onConfirm={(id) => void run(id as ResetKind)}
      actions={offered.current.map((kind) => {
        const words = actionWords[kind];
        const needsHome = kind === "sign_out" && signOutNeedsHome;
        return {
          ...words,
          id: kind,
          icon: <Icon icon={icons[kind]} />,
          disabled: needsHome,
          summary: needsHome
            ? needsHomeSummary
            : kind === "sign_out" && signOutSummary
              ? signOutSummary
              : words.summary,
          status: working === kind ? "working" : undefined,
          errorLine:
            failed?.kind === kind ? failureWords[failed.failure] : undefined,
        };
      })}
    />
  );
}

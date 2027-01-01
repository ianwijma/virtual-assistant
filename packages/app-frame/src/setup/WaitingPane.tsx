import { Desktop } from "@heem/assets/icons";
import { Banner, Loader } from "@heem/ui";
import type { ReactNode } from "react";
import { SetupPane } from "./Pane";

/** A household device waits for an admin. */
export function WaitingPane(props: {
  step: number;
  steps: number;
  /**
   * The number that the admin panel shows with the request (decision 2831).
   * Left out until home has said it.
   */
  matchNumber?: number;
  /** In place of the loader, such as that home cannot be reached. */
  notice?: ReactNode;
  /** One line about what did not work, while the waiting goes on. */
  problem?: string;
  /** The person can stop waiting. Left out: they cannot. */
  onStartOver?: () => void;
}) {
  return (
    <SetupPane
      step={props.step}
      steps={props.steps}
      symbol={Desktop}
      title="Waiting for approval"
      lead="An admin of the household approves this device."
      quietLink={
        props.onStartOver
          ? { label: "Start over", onClick: props.onStartOver }
          : undefined
      }
    >
      {props.matchNumber === undefined ? null : (
        <>
          <p className="type-display-xl m-[0] text-center">
            {props.matchNumber}
          </p>
          <p className="type-body m-[0] text-center text-text-2">
            Check that the admin sees the same number.
          </p>
        </>
      )}
      {props.notice ?? (
        <div className="flex items-center justify-center text-text-2">
          <Loader />
        </div>
      )}
      {props.problem ? <Banner kind="error">{props.problem}</Banner> : null}
    </SetupPane>
  );
}

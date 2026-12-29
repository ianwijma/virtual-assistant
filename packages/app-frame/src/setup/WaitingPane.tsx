import { Desktop } from "@heem/assets/icons";
import { Banner, Loader } from "@heem/ui";
import type { ReactNode } from "react";
import { SetupPane } from "./Pane";

/** A household device waits for an admin. */
export function WaitingPane(props: {
  step: number;
  steps: number;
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
      {props.notice ?? (
        <div className="flex items-center justify-center text-text-2">
          <Loader />
        </div>
      )}
      {props.problem ? <Banner kind="error">{props.problem}</Banner> : null}
    </SetupPane>
  );
}

import { Surface } from "@heem/ui";
import type { ReactNode } from "react";

// The dots of the steps. There is no Steps component in @heem/ui yet, so the
// dots are drawn here with the tokens.
function StepDots(props: { count: number; current: number }) {
  return (
    <div className="flex justify-center gap-2" aria-hidden="true">
      {Array.from({ length: props.count }, (_, index) => (
        <span
          key={index}
          className={`size-2 rounded-full ${index === props.current ? "bg-accent" : "bg-line"}`}
        />
      ))}
    </div>
  );
}

/** One step of the set-up: a centred pane, 384 wide, with the dots and a title. */
export function Pane(props: {
  step: number;
  steps: number;
  title: string;
  children: ReactNode;
}) {
  return (
    <div className="flex min-h-screen items-center justify-center p-6">
      <Surface className="flex w-96 flex-col gap-4 p-6">
        <StepDots count={props.steps} current={props.step} />
        <h1 className="type-title text-center">{props.title}</h1>
        {props.children}
      </Surface>
    </div>
  );
}

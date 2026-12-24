import { Check } from "@heem/assets/icons";
import { Icon } from "@heem/ui";
import type { StripStep } from "./screen";

const stateColour: Record<StripStep["state"], string> = {
  done: "text-success",
  current: "text-accent-text [font-weight:700]",
  todo: "text-text-2",
};

/**
 * The steps above the recording card: "1 Sentences", "2 Wake word". A step
 * that is done has a tick. A page-only part of the enrolment screens.
 */
export function StepsStrip({ steps }: { steps: StripStep[] }) {
  return (
    <ol
      aria-label="Steps"
      className="m-0 flex flex-none list-none items-center justify-center gap-2 p-0 type-caption text-[10px] tracking-[.03em]"
    >
      {steps.map((step, position) => (
        <li
          key={step.label}
          aria-current={step.state === "current" ? "step" : undefined}
          className="inline-flex items-center gap-2"
        >
          {position > 0 ? (
            <i
              aria-hidden="true"
              className="block h-px w-3 flex-none bg-line"
            />
          ) : null}
          <span
            className={`inline-flex items-center gap-1 whitespace-nowrap ${stateColour[step.state]}`}
          >
            {step.state === "done" ? (
              <Icon icon={Check} small style={{ width: 11, height: 11 }} />
            ) : null}
            {position + 1} {step.label}
          </span>
        </li>
      ))}
    </ol>
  );
}

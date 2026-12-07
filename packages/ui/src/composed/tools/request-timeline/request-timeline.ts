// The logic of the request timeline: which step is the slowest, where a bar
// sits on the line of time, and which times the axis names. Times are in
// milliseconds.

export type RequestStep = {
  name: string;
  /** The name of a tool, for a tool call. Shown in mono. */
  tool?: string;
  /** When the step began, from the start of the request. */
  start: number;
  /** How long it ran. For a failed step: how long it ran before it failed. */
  duration: number;
  /** A failed step has its bar in danger; the steps after it never ran. */
  failed?: boolean;
};

/** The index of the slowest step that did not fail, or -1 when there is none. */
export function slowestStepIndex(steps: RequestStep[]): number {
  let slowest = -1;
  steps.forEach((step, place) => {
    if (step.failed) return;
    if (slowest === -1 || step.duration > (steps[slowest]?.duration ?? 0)) {
      slowest = place;
    }
  });
  return slowest;
}

const round = (percent: number) => Math.round(percent * 100) / 100;

/** Where a step's bar starts and how long it is, in percent of the whole request. */
export function barPlace(
  step: Pick<RequestStep, "start" | "duration">,
  total: number,
): { from: number; value: number } {
  if (total <= 0) return { from: 0, value: 0 };
  return {
    from: round((step.start / total) * 100),
    value: round((step.duration / total) * 100),
  };
}

/** How long a request is against the longest in the list, 0 to 1. */
export function stripShare(total: number, longest: number): number {
  if (longest <= 0) return 1;
  return Math.min(1, Math.max(0, total / longest));
}

/** "0.71 s": a time in seconds, two places. */
export function formatSeconds(milliseconds: number): string {
  return `${(milliseconds / 1000).toFixed(2)} s`;
}

/** "40 ms". */
export function formatMilliseconds(milliseconds: number): string {
  return `${Math.round(milliseconds)} ms`;
}

export type AxisTick = {
  /** Place on the axis, in percent. */
  at: number;
  label: string;
};

// A tick this close to the end (in percent) would run into the end's own time.
const nearEnd = 6;

// The most gaps between the named times on the axis.
const mostGaps = 5;

/**
 * The gap between two named times: half a second, then 1, 2, 5, 10, 20 s and
 * so on, the first that leaves no more than five gaps.
 */
export function tickGap(total: number): number {
  let gap = 500;
  for (let decade = 1; total / gap > mostGaps; decade *= 10) {
    for (const base of [500, 1000, 2000, 5000]) {
      gap = base * decade;
      if (total / gap <= mostGaps) return gap;
    }
  }
  return gap;
}

/** 0, then a time every `tickGap`, then the total at the end. */
export function axisTicks(total: number): AxisTick[] {
  const ticks: AxisTick[] = [{ at: 0, label: "0" }];
  if (total <= 0) return ticks;
  const gap = tickGap(total);
  for (let time = gap; time < total; time += gap) {
    const at = round((time / total) * 100);
    if (at > 100 - nearEnd) break;
    ticks.push({ at, label: `${time / 1000} s` });
  }
  ticks.push({ at: 100, label: formatSeconds(total) });
  return ticks;
}

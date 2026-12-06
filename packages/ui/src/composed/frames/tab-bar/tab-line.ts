export type EaseCurve = readonly [number, number, number, number];

export type LineFrame = { transform: string; width: string; offset: number };

// The cubic-bezier easing as a function of progress, found by bisection.
function bezier([x1, y1, x2, y2]: EaseCurve) {
  const along = (a: number, b: number, t: number) =>
    3 * a * t * (1 - t) * (1 - t) + 3 * b * t * t * (1 - t) + t * t * t;
  return (progress: number) => {
    let low = 0;
    let high = 1;
    let t = progress;
    for (let step = 0; step < 28; step++) {
      t = (low + high) / 2;
      if (along(x1, x2, t) < progress) low = t;
      else high = t;
    }
    return along(y1, y2, t);
  };
}

export type StretchOptions = {
  /** Left edge of the line before and after, in pixels. */
  from: number;
  to: number;
  /** The line's own width, where it ends. */
  width: number;
  /** The width it has at the start; an interrupted run starts stretched. Defaults to `width`. */
  fromWidth?: number;
  /** How far the head passes the new place: one step, s-1. */
  pass: number;
  /** Seconds: the tail starts after `fast` and both edges travel for `base`. */
  fast: number;
  base: number;
  ease: EaseCurve;
};

const SAMPLES = 24;

/**
 * The line of the tab bar going to a newly open area, as "B" of the film:
 * the head leaves first, the tail starts after Fast and catches up, and the
 * head settles back from its pass. Both edges run on their own clock, so the
 * easing is sampled into keyframes. Total time is `fast + base`.
 */
export function stretchFrames(options: StretchOptions): LineFrame[] {
  const { from, to, width, pass, fast, base, ease } = options;
  const toRight = to > from;
  // The right edge at the start.
  const startRight = from + (options.fromWidth ?? width);
  const curve = bezier(ease);
  const total = fast + base;
  const frames: LineFrame[] = [];
  for (let sample = 0; sample <= SAMPLES; sample++) {
    const time = (total * sample) / SAMPLES;
    const head = curve(Math.min(1, time / base));
    const tail = curve(Math.max(0, Math.min(1, (time - fast) / base)));
    let left: number;
    let right: number;
    if (toRight) {
      left = from + (to - from) * tail;
      right =
        startRight + (to + width + pass - startRight) * head - pass * tail;
    } else {
      right = startRight + (to + width - startRight) * tail;
      left = from + (to - pass - from) * head + pass * tail;
    }
    frames.push({
      transform: `translateX(${left}px)`,
      width: `${Math.max(2, right - left)}px`,
      offset: sample / SAMPLES,
    });
  }
  return frames;
}

// The heights of the board's bars, in the order they stand.
const barShapes = [
  10, 18, 30, 44, 36, 22, 40, 52, 34, 20, 28, 46, 38, 24, 14, 32, 48, 40, 26,
  18, 34, 44, 30, 16, 12, 24, 38, 28, 18, 10,
];
const barCount = 26;
const quietest = -50;
const loudest = -10;

/** 0 at -50 dBFS and below, 1 at -10 dBFS and above. */
export function levelShare(levelDbfs: number): number {
  return Math.min(
    1,
    Math.max(0, (levelDbfs - quietest) / (loudest - quietest)),
  );
}

/**
 * The live sound level as 26 small bars, 26 high. `idle` (paused) draws them
 * flat and grey. A page-only part of the enrolment screens.
 */
export function LevelMeter({
  levelDbfs,
  idle,
}: {
  levelDbfs: number;
  idle?: boolean;
}) {
  const share = levelShare(levelDbfs);
  return (
    <span
      role="img"
      aria-label={idle ? "Quiet" : "Sound level"}
      className="flex h-[26px] flex-none items-center justify-center gap-[2px]"
    >
      {Array.from({ length: barCount }, (_, bar) => {
        const shape = barShapes[bar % barShapes.length] ?? 10;
        const height = idle
          ? 3
          : Math.max(3, Math.round((shape / 54) * 24 * share));
        return (
          <i
            key={bar}
            className={`block w-[3px] rounded-[3px] ${idle ? "bg-text-3" : "bg-accent"}`}
            style={{ height }}
          />
        );
      })}
    </span>
  );
}

import type { TakeDot } from "./screen";

const dotLook: Record<TakeDot, string> = {
  done: "border-accent bg-accent",
  current: "border-accent bg-accent-soft shadow-[0_0_0_4px_var(--accent-soft)]",
  paused: "border-text-3 bg-control shadow-[0_0_0_4px_var(--control)]",
  todo: "border-text-3 bg-transparent",
};

/** One dot for each take of the part: done, now, paused or still to come. */
export function TakeDots({ dots }: { dots: TakeDot[] }) {
  return (
    <span
      role="img"
      aria-label={`${dots.filter((dot) => dot === "done").length} of ${dots.length} recorded`}
      className="flex flex-none items-center justify-center gap-3"
    >
      {dots.map((dot, take) => (
        <i
          key={take}
          className={`box-border block size-3 rounded-full border-2 border-solid ${dotLook[dot]}`}
        />
      ))}
    </span>
  );
}

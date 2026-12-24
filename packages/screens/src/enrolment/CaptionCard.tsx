/**
 * The card under the figure: a small label, what the person says, and an
 * optional line under it. `small` is the sentence size. A page-only part of
 * the enrolment screens.
 */
export function CaptionCard({
  label,
  text,
  small,
  hint,
}: {
  label: string;
  text: string;
  small?: boolean;
  hint?: string;
}) {
  return (
    <div className="box-border max-w-full rounded-lg border border-line border-solid bg-glass-solid px-3 py-2 text-center shadow-[var(--shadow-1)] [.compact_&]:px-4 [.compact_&]:py-3">
      <span className="mb-[2px] block type-caption text-[10px] text-accent-text uppercase tracking-[.04em]">
        {label}
      </span>
      <div
        className={
          small
            ? "[font:600_17px/22px_var(--font-sans)] [.compact_&]:[font:600_19px/25px_var(--font-sans)] tracking-[-.005em]"
            : "[font:700_22px/27px_var(--font-sans)] [.compact_&]:[font:700_26px/31px_var(--font-sans)] tracking-[-.01em]"
        }
      >
        {text}
      </div>
      {hint ? (
        <span className="mt-1 block type-label text-text-2">{hint}</span>
      ) : null}
    </div>
  );
}

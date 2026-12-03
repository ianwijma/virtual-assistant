import { HeemIconProvider } from "@heem/assets/icons";
import type { ReactNode } from "react";

const cells = [
  { name: "Light, roomy", classes: "light" },
  { name: "Light, compact", classes: "light compact" },
  { name: "Dark, roomy", classes: "dark" },
  { name: "Dark, compact", classes: "dark compact" },
];

/**
 * Shows its children four times: light and dark, roomy and compact.
 * Use it with `parameters: { ownScheme: true }` on the story, so the
 * toolbar's scheme and density are left out.
 */
export function StoryGrid({ children }: { children: ReactNode }) {
  return (
    <div className="grid grid-cols-2 gap-4">
      {cells.map((cell) => (
        <div
          key={cell.name}
          className={`${cell.classes} rounded-md border border-line bg-bg p-4 text-text`}
        >
          <HeemIconProvider small>
            <p className="type-caption mb-3 text-text-2">{cell.name}</p>
            {children}
          </HeemIconProvider>
        </div>
      ))}
    </div>
  );
}

/** A wrapping row of things, with an optional caption above it. */
export function StoryRow({
  label,
  children,
}: {
  label?: string;
  children: ReactNode;
}) {
  return (
    <div>
      {label ? <p className="type-caption mb-2 text-text-2">{label}</p> : null}
      <div className="flex flex-wrap items-center gap-4">{children}</div>
    </div>
  );
}

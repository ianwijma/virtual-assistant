import { Character } from "@heem/ui";
import type { ReactNode } from "react";

/**
 * The assistant's figure with two halos round it. `children` is the whole
 * figure, drawn by the app at `size` wide; without it the catalogue's
 * placeholder character stands in. A page-only part of the enrolment screens.
 */
export function FigureStage({
  size,
  listening,
  children,
}: {
  size: number;
  listening?: boolean;
  children?: ReactNode;
}) {
  const placeholder = children === undefined || children === null;
  const height = placeholder ? size * 1.5 : size * 0.9;
  const halo = placeholder ? size * 1.6 : size;
  const ring = "absolute rounded-full border-2 border-solid border-accent";
  return (
    <div
      aria-hidden="true"
      className="relative grid flex-none place-items-center"
      style={{ width: size + 30, height: height + 26 }}
    >
      <span
        className={`${ring} opacity-[.22]`}
        style={{ width: halo + 26, height: halo + 26 }}
      />
      <span
        className={`${ring} opacity-45`}
        style={{ width: halo + 10, height: halo + 10 }}
      />
      <span className="relative flex" style={{ width: size }}>
        {placeholder ? (
          <Character size={size} listening={listening} />
        ) : (
          children
        )}
      </span>
    </div>
  );
}

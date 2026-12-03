import type { CSSProperties, HTMLAttributes } from "react";

type DivProps = HTMLAttributes<HTMLDivElement>;

function join(...parts: (string | false | undefined)[]) {
  return parts.filter(Boolean).join(" ");
}

// The backdrop: a soft field of colour that takes the accent, over --bg.
const backdropGround: CSSProperties = {
  background: [
    "radial-gradient(60% 70% at 10% 12%, color-mix(in srgb, var(--backdrop-a, var(--accent)) var(--backdrop-1), transparent) 0, transparent 70%)",
    "radial-gradient(55% 65% at 94% 24%, color-mix(in srgb, var(--accent-2) var(--backdrop-1), transparent) 0, transparent 70%)",
    "radial-gradient(70% 60% at 55% 108%, color-mix(in srgb, var(--backdrop-a, var(--accent)) var(--backdrop-2), transparent) 0, transparent 70%)",
    "var(--bg)",
  ].join(", "),
};

/** The soft accent backdrop that sits behind everything. */
export function Backdrop({ className, style, ...rest }: DivProps) {
  return (
    <div
      className={className}
      style={{ ...backdropGround, ...style }}
      {...rest}
    />
  );
}

// A stand-in for a photo wallpaper, for stories only. The colours are the page's own.
const wallpaperGround: CSSProperties = {
  background: [
    "radial-gradient(40% 50% at 20% 30%, #f6c98a 0, transparent 70%)",
    "radial-gradient(45% 55% at 80% 20%, #7fb5d8 0, transparent 70%)",
    "radial-gradient(60% 60% at 60% 95%, #4f7a5a 0, transparent 70%)",
    "#c9b9a4",
  ].join(", "),
};

/** A stand-in for a photo wallpaper, or for the desktop behind the launcher. */
export function Wallpaper({ className, style, ...rest }: DivProps) {
  return (
    <div
      className={className}
      style={{ ...wallpaperGround, ...style }}
      {...rest}
    />
  );
}

export type GlassProps = DivProps & {
  /** Thick glass: the launcher, sheets and menus. */
  thick?: boolean;
  /** Where glass cannot be drawn: a flat tint, or solid with a thin line. */
  fallback?: "no-blur" | "solid";
};

const glassBase =
  "border border-solid border-glass-edge " +
  "backdrop-blur-glass backdrop-saturate-[var(--glass-saturate)] " +
  // The same fallbacks, taken by the device itself.
  "motion-reduce:transition-none " +
  "supports-[not(backdrop-filter:blur(1px))]:backdrop-filter-none " +
  "supports-[not(backdrop-filter:blur(1px))]:bg-glass-flat " +
  "[@media(prefers-reduced-transparency:reduce)]:backdrop-filter-none " +
  "[@media(prefers-reduced-transparency:reduce)]:bg-glass-solid " +
  "[@media(prefers-reduced-transparency:reduce)]:border-line";

const fallbacks = {
  "no-blur": "backdrop-filter-none bg-glass-flat",
  solid: "backdrop-filter-none bg-glass-solid border-line",
};

/** Glass: for what floats. Bars and cards. */
export function Glass({ thick, fallback, className, ...rest }: GlassProps) {
  return (
    <div
      className={join(
        glassBase,
        thick
          ? "rounded-xl bg-glass-thick shadow-[var(--shadow-3),inset_0_1px_0_var(--glass-edge)]"
          : "rounded-lg bg-glass shadow-[var(--shadow-2),inset_0_1px_0_var(--glass-edge)]",
        fallback && fallbacks[fallback],
        className,
      )}
      // Marks the glass, so a control inside can take its ground from it.
      data-glass=""
      {...rest}
    />
  );
}

export type SurfaceProps = DivProps & {
  /** 1 is the plain surface; 2 is a plain box inside plain content. */
  level?: 1 | 2;
};

/** The plain surface, for what is read: lists, logs and text. No blur. */
export function Surface({ level = 1, className, ...rest }: SurfaceProps) {
  return (
    <div
      className={join(
        "rounded-lg border border-solid border-line",
        level === 1
          ? "[background:var(--surface-tint),var(--surface)]"
          : "bg-surface-2",
        className,
      )}
      // Marks a plain surface, so a control inside can take its ground from it.
      data-surface={level === 1 ? "" : undefined}
      {...rest}
    />
  );
}

/** The dimmed layer behind a sheet. Fill the parent with it, or pass a size. */
export function Scrim({ className, style, ...rest }: DivProps) {
  return (
    <div
      className={className}
      style={{
        background: "color-mix(in srgb, var(--bg) 55%, transparent)",
        ...style,
      }}
      {...rest}
    />
  );
}

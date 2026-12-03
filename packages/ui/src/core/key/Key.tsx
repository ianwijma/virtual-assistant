import type { HTMLAttributes } from "react";
import { cx as join } from "../shared/hooks";

/** One keyboard key, as a cap. Desktop only: other clients show no key hints. */
export function Key({ className, ...rest }: HTMLAttributes<HTMLElement>) {
  return (
    <kbd
      className={join(
        "box-border inline-grid h-5 min-w-5 place-items-center whitespace-nowrap rounded-xs border border-line border-solid bg-control px-1 text-text-2",
        // `!` because the type class sets the caption's own spacing.
        "type-caption [letter-spacing:0]! normal-case",
        className,
      )}
      {...rest}
    />
  );
}

export type KeysProps = Omit<HTMLAttributes<HTMLSpanElement>, "children"> & {
  /** The keys that are pressed together, such as ["Ctrl", "⇧", "V"]. */
  keys: string[];
};

/** A chord: keys that are pressed together. */
export function Keys({ keys, className, ...rest }: KeysProps) {
  return (
    <span
      className={join("inline-flex items-center gap-1", className)}
      {...rest}
    >
      {keys.map((key, place) => (
        // The same key can come twice in a chord, so the place is part of the key.
        <Key key={`${place}-${key}`}>{key}</Key>
      ))}
    </span>
  );
}

export type HintProps = HTMLAttributes<HTMLSpanElement> & {
  /** One key, or the keys of a chord. */
  keys: string | string[];
  /** The last hint of a footer line: it sits at the far side. */
  end?: boolean;
};

/** The keys, then the word that says what they do. */
export function Hint({ keys, end, className, children, ...rest }: HintProps) {
  return (
    <span
      className={join(
        "inline-flex items-center gap-2 whitespace-nowrap text-text-2 type-label",
        end && "ml-auto",
        className,
      )}
      {...rest}
    >
      {typeof keys === "string" ? <Key>{keys}</Key> : <Keys keys={keys} />}
      {children}
    </span>
  );
}

/** A footer line of hints. */
export function Hints({ className, ...rest }: HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={join("flex items-center gap-4 px-3 py-2", className)}
      {...rest}
    />
  );
}

import { CaretRight, Check } from "@heem/assets/icons";
import type { HTMLAttributes, ReactNode } from "react";

function join(...parts: (string | false | undefined)[]) {
  return parts.filter(Boolean).join(" ");
}

const iconSize = "[&>svg]:size-icon-sm!";

export type LabelProps = HTMLAttributes<HTMLElement> & {
  /** The id of the control, for a label of a field. */
  htmlFor?: string;
  /**
   * `section`: an uppercase caption over a group. `day`: sentence case.
   * `field`: the label of a form field, in label type.
   */
  kind?: "section" | "day" | "field";
  /** A small icon before the words, such as a lock for what only an admin can change. */
  icon?: ReactNode;
};

/** The small text that gives a screen its structure. */
export function Label({
  kind = "section",
  icon,
  className,
  children,
  ...rest
}: LabelProps) {
  // Only the label of a field is a <label>; pass `htmlFor` to tie it to its control.
  const Tag = kind === "field" ? "label" : "div";
  return (
    <Tag
      className={join(
        "flex items-center gap-2 text-text-2",
        "transition-colors duration-fast ease-standard",
        iconSize,
        kind === "field"
          ? "type-label tracking-normal normal-case"
          : "px-pad pt-2 pb-1 type-caption",
        kind === "section" && "tracking-[.04em]! uppercase",
        kind === "day" && "tracking-normal normal-case",
        className,
      )}
      {...rest}
    >
      {icon}
      {children}
    </Tag>
  );
}

export type PathProps = Omit<HTMLAttributes<HTMLElement>, "children"> & {
  /** The pages from the first to the one you are on, which is the last. */
  parts: string[];
};

/** Where you are. The page you are on is in bold. */
export function Path({ parts, className, ...rest }: PathProps) {
  return (
    <nav
      aria-label="Path"
      className={join(
        "flex items-center gap-1 whitespace-nowrap text-text-2 type-label",
        iconSize,
        className,
      )}
      {...rest}
    >
      {parts.map((part, place) => {
        const last = place === parts.length - 1;
        return (
          <span key={part} className="flex items-center gap-1">
            {last ? (
              <b aria-current="page" className="font-semibold text-text">
                {part}
              </b>
            ) : (
              part
            )}
            {last ? null : (
              <span
                aria-hidden="true"
                className="flex text-text-3 [&>svg]:size-icon-sm!"
              >
                <CaretRight />
              </span>
            )}
          </span>
        );
      })}
    </nav>
  );
}

export type DividerProps = Omit<HTMLAttributes<HTMLElement>, "children"> & {
  /** Inset to the width of the rows. */
  inset?: boolean;
  /** A word in the middle. */
  word?: string;
  /** A small button at the end. */
  tool?: ReactNode;
};

/** A thin line, which may hold a word or end in a small button. */
export function Divider({
  inset,
  word,
  tool,
  className,
  ...rest
}: DividerProps) {
  if (word || tool) {
    const line = "h-px flex-1 bg-line";
    return (
      // biome-ignore lint/a11y/useSemanticElements: an <hr> cannot hold a word or a button
      <div
        role="separator"
        className={join(
          "flex items-center gap-2 text-text-2 type-caption",
          className,
        )}
        {...rest}
      >
        <span className={line} />
        {word}
        {word ? <span className={line} /> : null}
        {tool}
      </div>
    );
  }
  return (
    <hr
      className={join(
        "m-0 block h-px border-0 bg-line",
        inset && "mx-pad",
        className,
      )}
      {...rest}
    />
  );
}

/** One sentence for a list with nothing in it. */
export function EmptyLine({
  className,
  ...rest
}: HTMLAttributes<HTMLParagraphElement>) {
  return (
    <p
      className={join("m-0 p-pad text-text-2 type-body", className)}
      {...rest}
    />
  );
}

export type NoteProps = HTMLAttributes<HTMLSpanElement> & {
  /** The note sits on glass: an error gets a solid ground. */
  onGlass?: boolean;
};

const note =
  "flex w-fit items-center gap-2 type-label transition-opacity duration-base ease-standard";

/** A line that says something went right: a green tick with words. */
export function NoteOk({ className, children, ...rest }: NoteProps) {
  return (
    <span
      role="status"
      className={join(note, "text-text-2", className)}
      {...rest}
    >
      <Check className="size-icon-sm text-success" aria-hidden="true" />
      {children}
    </span>
  );
}

/** A line that says something went wrong, in the danger colour. */
export function NoteError({ onGlass, className, ...rest }: NoteProps) {
  return (
    <span
      role="alert"
      className={join(
        note,
        "[font-weight:600]! text-danger",
        onGlass && "rounded-xs bg-glass-solid px-2 py-1",
        className,
      )}
      {...rest}
    />
  );
}

import { CaretLeft } from "@heem/assets/icons";
import type {
  AnchorHTMLAttributes,
  ButtonHTMLAttributes,
  ReactNode,
} from "react";

function join(...parts: (string | false | undefined)[]) {
  return parts.filter(Boolean).join(" ");
}

const focus =
  "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent rounded-xs";

const link =
  "cursor-pointer whitespace-nowrap text-text-2 type-label underline " +
  "[text-underline-offset:var(--s-1)] " +
  "transition-[color,opacity,text-decoration-color,text-decoration-thickness] duration-fast ease-standard " +
  "hover:text-text hover:[text-decoration-thickness:var(--focus-ring)] " +
  "active:text-text active:opacity-70";

export type LinkProps = AnchorHTMLAttributes<HTMLAnchorElement> &
  ButtonHTMLAttributes<HTMLButtonElement>;

/**
 * Words that go somewhere else. With an `href` it is an anchor; without one
 * it is a button that looks the same, for "Try again" and the like.
 */
export function Link({ className, children, ...rest }: LinkProps) {
  const classes = join(link, focus, className);
  if (rest.href !== undefined) {
    return (
      <a
        className={classes}
        {...(rest as AnchorHTMLAttributes<HTMLAnchorElement>)}
      >
        {children}
      </a>
    );
  }
  return (
    <button
      type="button"
      // A button resets its font and padding; the link classes bring the look back.
      className={join(classes, "border-0 bg-transparent p-[0px]")}
      {...(rest as ButtonHTMLAttributes<HTMLButtonElement>)}
    >
      {children}
    </button>
  );
}

// The arrow nudges left on a press and returns. Not with reduced motion.
const back =
  "inline-flex cursor-pointer items-center gap-1 whitespace-nowrap border-0 bg-transparent p-[0px] text-text-2 type-label " +
  "transition-[color,opacity] duration-fast ease-standard " +
  "hover:text-text active:text-text active:opacity-70 " +
  "[&>svg]:size-icon-sm! [&>svg]:transition-[translate] [&>svg]:duration-fast [&>svg]:ease-spring " +
  "active:[&>svg]:[translate:calc(var(--s-1)*-1)_0] " +
  "motion-reduce:active:[&>svg]:[translate:none] " +
  "in-[.reduced-motion]:active:[&>svg]:[translate:none]";

export type BackLinkProps = Omit<
  AnchorHTMLAttributes<HTMLAnchorElement> &
    ButtonHTMLAttributes<HTMLButtonElement>,
  "children"
> & {
  /** The place it goes back to, such as "Devices". */
  children: ReactNode;
};

/** The way out of a page you went into: plain text with an arrow pointing left. */
export function BackLink({ className, children, ...rest }: BackLinkProps) {
  const classes = join(back, focus, className);
  if (rest.href !== undefined) {
    return (
      <a
        className={classes}
        {...(rest as AnchorHTMLAttributes<HTMLAnchorElement>)}
      >
        <CaretLeft />
        {children}
      </a>
    );
  }
  return (
    <button
      type="button"
      className={classes}
      {...(rest as ButtonHTMLAttributes<HTMLButtonElement>)}
    >
      <CaretLeft />
      {children}
    </button>
  );
}

import { motion } from "motion/react";
import type {
  ButtonHTMLAttributes,
  CSSProperties,
  HTMLAttributes,
  ReactNode,
} from "react";
import { useMotionTokens } from "../../motion";
import { cx as join, useIsReducedMotion } from "../shared/hooks";

export type AvatarSize = 24 | 32 | 44 | 64;

// A stand-in for a person's photo, until a real one is given.
export const photoStandIn =
  "radial-gradient(circle at 50% 36%, var(--text-3) 0 19%, transparent 20%), " +
  "radial-gradient(ellipse at 50% 102%, var(--text-2) 0 44%, transparent 45%), var(--control-hover)";

// Each size sets its diameter, its ring and the gap between ring and photo.
// The ring and gap widths are fractions of s-1 (see the page's table).
const sizes: Record<AvatarSize, string> = {
  24:
    "[--d:var(--s-6)] [--rw:calc(var(--s-1)/2)] [--rg:calc(var(--s-1)/4)] " +
    "type-caption",
  32:
    "[--d:var(--s-8)] [--rw:calc(var(--s-1)/2)] [--rg:calc(var(--s-1)/2)] " +
    "type-label",
  44:
    "[--d:calc(var(--s-10)+var(--s-1))] [--rw:calc(var(--s-1)*.75)] [--rg:calc(var(--s-1)*.75)] " +
    "type-heading",
  64:
    "[--d:var(--s-16)] [--rw:calc(var(--s-1)*.75)] [--rg:var(--s-1)] " +
    "type-title",
};

export type AvatarProps = HTMLAttributes<HTMLSpanElement> & {
  size?: AvatarSize;
  /** The initial, when there is no photo. */
  children?: ReactNode;
  /** A photo: its address, or `true` for the stand-in. */
  photo?: string | boolean;
  /** The person's name, for screen readers. */
  name?: string;
};

/**
 * A person: a round photo or an initial inside a ring of their accent.
 * Put the person's accent class (`accent-tide` ...) on it.
 */
export function Avatar({
  size = 32,
  photo,
  name,
  className,
  style,
  children,
  ...rest
}: AvatarProps) {
  const ground: CSSProperties = photo
    ? {
        background:
          typeof photo === "string"
            ? `center / cover no-repeat url("${photo}")`
            : photoStandIn,
        backgroundClip: "content-box",
        backgroundOrigin: "content-box",
      }
    : {};
  return (
    <span
      {...(name ? { role: "img", "aria-label": name } : {})}
      className={join(
        "box-border grid size-(--d) flex-none place-items-center rounded-full",
        "border-(length:--rw) border-solid border-accent p-(--rg)",
        "bg-accent-soft bg-clip-content text-text",
        sizes[size],
        // `!` because the type classes set the whole `font` shorthand.
        "[font-weight:600]! tracking-[0]! normal-case",
        photo && "text-[0px]!",
        className,
      )}
      style={{ ...ground, ...style }}
      {...rest}
    >
      {photo ? null : children}
    </span>
  );
}

export type AvatarStackProps = HTMLAttributes<HTMLSpanElement>;

/**
 * Avatars that overlap, each cut out from the next by a gap of the solid
 * glass, or of the page on a plain surface.
 */
export function AvatarStack({ className, ...rest }: AvatarStackProps) {
  return (
    <span
      className={join(
        "inline-flex",
        "[--avatar-ground:var(--glass-solid)] in-[[data-surface]]:[--avatar-ground:var(--bg)]",
        "[&>*]:[box-shadow:inset_0_0_0_var(--rg)_var(--avatar-ground)]",
        "[&>*+*]:-ml-2",
        className,
      )}
      {...rest}
    />
  );
}

export type AvatarLineProps = HTMLAttributes<HTMLSpanElement> & {
  avatar: ReactNode;
  name: string;
  /** The line under the name, such as a role. */
  detail?: string;
};

/** An avatar with a name and a role. */
export function AvatarLine({
  avatar,
  name,
  detail,
  className,
  ...rest
}: AvatarLineProps) {
  return (
    <span
      className={join("flex min-w-[0] items-center gap-3", className)}
      {...rest}
    >
      {avatar}
      <span className="flex min-w-[0] flex-col">
        <span className="type-body-strong">{name}</span>
        {detail ? (
          <span className="type-label text-text-2">{detail}</span>
        ) : null}
      </span>
    </span>
  );
}

export type AccountChoiceProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "children" | "name"
> & {
  /** The avatar, at 44. */
  avatar: ReactNode;
  name: string;
  /** This person is the chosen one. */
  chosen?: boolean;
};

/**
 * A person to choose, as in the account switch: an avatar over a name.
 * Put the person's accent class on it too, for the chosen ground.
 */
export function AccountChoice({
  avatar,
  name,
  chosen,
  className,
  ...rest
}: AccountChoiceProps) {
  return (
    <button
      type="button"
      aria-pressed={chosen}
      className={join(
        "flex cursor-pointer select-none flex-col items-center gap-2 rounded-lg border-0 p-3 text-text",
        "type-label [font-weight:600]!",
        // The press gives a little on the spring; the ground fades on the
        // standard easing. CSS, so the pressed still can be shown in a story.
        "transition-[scale,background-color,outline-color] duration-fast ease-[var(--spring),var(--ease),var(--ease)]",
        "active:scale-[0.97] disabled:scale-[1] motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1]",
        "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent",
        chosen
          ? "bg-accent-soft hover:bg-[color-mix(in_srgb,var(--accent)_22%,transparent)]"
          : "bg-transparent hover:bg-control-hover",
        "disabled:pointer-events-none disabled:text-text-3",
        className,
      )}
      {...rest}
    >
      {/* The ring swells inside the padding, so nothing around it moves. */}
      <span
        className={join(
          "flex transition-[scale] duration-base ease-spring motion-reduce:transition-none in-[.reduced-motion]:transition-none",
          chosen &&
            "scale-[1.06] motion-reduce:scale-100 in-[.reduced-motion]:scale-100",
        )}
      >
        {avatar}
      </span>
      {name}
    </button>
  );
}

export type CharacterProps = HTMLAttributes<HTMLSpanElement> & {
  /** The head's width in pixels. */
  size?: number;
  listening?: boolean;
  muted?: boolean;
};

/**
 * A placeholder for the assistant's figure (Juno has a thread of its own).
 * Always drawn whole, head and body. It is never a person's avatar.
 */
export function Character({
  size = 64,
  listening,
  muted,
  className,
  style,
  ...rest
}: CharacterProps) {
  const t = useMotionTokens();
  const still = useIsReducedMotion();
  const head = `${size}px`;
  return (
    <span
      aria-hidden="true"
      className={join(
        "inline-flex flex-none flex-col items-center",
        muted && "opacity-60 grayscale",
        className,
      )}
      style={style}
      {...rest}
    >
      <motion.span
        className="relative z-10 block flex-none"
        style={{
          width: head,
          height: head,
          borderRadius: "42% 42% 46% 46% / 48% 48% 44% 44%",
          background: "linear-gradient(160deg, var(--accent-2), var(--accent))",
          boxShadow: `0 0 ${size * 0.4}px -6px var(--accent), inset 0 ${size * -0.08}px ${size * 0.16}px rgba(0,0,0,.18)`,
        }}
        animate={listening && !still ? { scale: 1.06 } : { scale: 1 }}
        transition={
          listening
            ? {
                duration: 1.6,
                ease: t.ease,
                repeat: Number.POSITIVE_INFINITY,
                repeatType: "reverse",
              }
            : { duration: t.fast }
        }
      >
        <span
          className="absolute rounded-full"
          style={{
            top: "40%",
            left: "30%",
            width: "10%",
            height: "16%",
            background: "#fff",
          }}
        />
        <span
          className="absolute rounded-full"
          style={{
            top: "40%",
            right: "30%",
            width: "10%",
            height: "16%",
            background: "#fff",
          }}
        />
      </motion.span>
      <span
        className="block"
        style={{
          width: size * 0.78,
          height: size * 0.9,
          marginTop: size * -0.08,
          borderRadius: "40% 40% 28% 28% / 34% 34% 20% 20%",
          background:
            "linear-gradient(180deg, var(--accent), color-mix(in srgb, var(--accent) 70%, var(--bg)))",
        }}
      />
    </span>
  );
}

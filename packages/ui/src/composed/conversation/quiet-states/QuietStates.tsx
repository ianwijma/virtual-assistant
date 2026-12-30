import { CloudSlash } from "@heem/assets/icons";
import type { HTMLAttributes } from "react";
import { Banner, type BannerProps } from "../../../core/banner/Banner";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";

// The quiet states add no component of their own: waiting is the core wait
// line, nothing in it is the core empty line. These are the three parts that
// carry fixed words.

const smallIcon = { width: "var(--s-3)", height: "var(--s-3)" };

export type WaitingToSendMarkProps = HTMLAttributes<HTMLSpanElement>;

/** The mark on a change that is kept on the device until home is back. */
export function WaitingToSendMark({
  className,
  ...rest
}: WaitingToSendMarkProps) {
  return (
    <span className={cx("flex items-center gap-1", className)} {...rest}>
      <Icon icon={CloudSlash} style={smallIcon} />
      Waiting to send
    </span>
  );
}

export type WaitingCountProps = HTMLAttributes<HTMLSpanElement> & {
  /** How many changes wait to be sent. */
  count: number;
  /**
   * `short`: "1 waiting", in the bar. `number`: the number alone, in a bar
   * that has little room. `wide`: "2 changes waiting", beside a page title.
   */
  form?: "short" | "number" | "wide";
};

/** The words of the chip beside a page title. */
function waitingWords(count: number) {
  return `${count} ${count === 1 ? "change" : "changes"} waiting`;
}

/** The one chip that counts the changes that wait, wherever it shows. */
export function WaitingCount({
  count,
  form = "short",
  className,
  ...rest
}: WaitingCountProps) {
  return (
    <Chip
      kind="accent"
      className={cx(
        "flex-none type-label! [font-weight:600]! tracking-[0]! normal-case!",
        className,
      )}
      {...rest}
    >
      <Icon icon={CloudSlash} small />
      {form === "number"
        ? count
        : form === "wide"
          ? waitingWords(count)
          : `${count} waiting`}
    </Chip>
  );
}

export type OutOfReachBannerProps = Omit<
  BannerProps,
  "kind" | "action" | "children"
> & {
  /** The time of the saved copy, such as "14:02". Leave it out where no copy is shown (the admin panel). */
  savedAt?: string;
  /** Home answers, on an older version than this page: nothing is sent to it. */
  isHomeOlder?: boolean;
  onTryAgain?: () => void;
};

/** The banner for home out of reach. It goes at once when home is back. */
export function OutOfReachBanner({
  savedAt,
  isHomeOlder = false,
  onTryAgain,
  ...rest
}: OutOfReachBannerProps) {
  const awayWords = savedAt
    ? `Home cannot be reached. Showing the copy from ${savedAt}.`
    : "Home cannot be reached.";
  return (
    <Banner
      kind="warning"
      action={
        <Button size="small" onClick={onTryAgain}>
          Try again
        </Button>
      }
      {...rest}
    >
      {isHomeOlder
        ? "Home runs an older version. Your changes wait here until home is updated."
        : awayWords}
    </Banner>
  );
}

import { Clock } from "@heem/assets/icons";
import type { HTMLAttributes, ReactNode } from "react";
import { Character } from "../../../core/avatar/Avatar";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { Path } from "../../../core/label/Label";
import { cx } from "../../../core/shared/hooks";

export type PageHeadProps = Omit<HTMLAttributes<HTMLElement>, "title"> & {
  /** The pages from the first to the one you are on. Left out, there is no path. */
  path?: string[];
  title: ReactNode;
  /** The one sentence that says what the page is for. */
  sentence?: ReactNode;
  /**
   * One leading mark: a large `IconBox`, an `Avatar` (44) or a
   * `PageHeadCharacter`. Never two. It is not shown on a narrow screen.
   */
  leading?: ReactNode;
  /** A status chip, right after the title: `<Chip kind="success" dot>Online</Chip>`. */
  status?: ReactNode;
  /** The changes waiting to be sent. The chip goes when it is 0 or left out. */
  waitingCount?: number;
  /** A narrow screen: the title is in the top bar, so the head is the sentence only. */
  narrow?: boolean;
};

/** The words of the chip that counts the changes waiting to be sent. */
export function waitingWords(count: number) {
  return `${count} ${count === 1 ? "change" : "changes"} waiting`;
}

/**
 * The whole small character, to lead a page head: 44 wide when roomy and 40
 * when compact. Put the assistant's accent class on it.
 */
export function PageHeadCharacter({ className }: { className?: string }) {
  return (
    <span className={cx("flex", className)}>
      <span className="flex in-[.compact]:hidden">
        <Character size={44} />
      </span>
      <span className="hidden in-[.compact]:flex">
        <Character size={40} />
      </span>
    </span>
  );
}

/**
 * The top of a settings page: the path, the title and one sentence. It sits
 * on the plain page, not on glass, and nothing in it can be pressed.
 */
export function PageHead({
  path,
  title,
  sentence,
  leading,
  status,
  waitingCount,
  narrow,
  className,
  ...rest
}: PageHeadProps) {
  if (narrow) {
    return (
      <header className={cx("min-w-[0] px-pad pt-1 pb-3", className)} {...rest}>
        {sentence ? (
          <p className="m-[0] max-w-[64ch] type-body text-text-2">{sentence}</p>
        ) : null}
      </header>
    );
  }
  return (
    <header
      className={cx("flex min-w-[0] items-start gap-4 pt-2 pb-3", className)}
      {...rest}
    >
      {leading ? <span className="mt-1 flex flex-none">{leading}</span> : null}
      <div className="flex min-w-[0] flex-1 flex-col gap-1">
        {path ? (
          <Path
            parts={path}
            className="min-w-[0] overflow-hidden [&>span]:flex-none [&>span:last-child]:min-w-[0] [&>span:last-child]:shrink [&_b]:min-w-[0] [&_b]:overflow-hidden [&_b]:text-ellipsis"
          />
        ) : null}
        <div className="flex min-w-[0] flex-wrap items-center gap-x-3 gap-y-1">
          <h1 className="m-[0] min-w-[0] type-display text-text [overflow-wrap:anywhere] in-[.compact]:type-title">
            {title}
          </h1>
          {status}
          {waitingCount ? (
            <Chip className="ml-auto">
              <Icon icon={Clock} small />
              {waitingWords(waitingCount)}
            </Chip>
          ) : null}
        </div>
        {sentence ? (
          <p className="m-[0] max-w-[64ch] type-body text-text-2">{sentence}</p>
        ) : null}
      </div>
    </header>
  );
}

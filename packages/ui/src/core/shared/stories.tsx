import { type ReactNode, useEffect, useRef } from "react";
import { Backdrop, Glass, Surface } from "../surface/Surface";

// Helpers for the stories of the controls. Not part of the library.

/** A specimen with its name under it, as on the pages. */
export function Cell({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <figure className="m-[0] flex min-w-[0] flex-col items-start gap-[6px]">
      {children}
      <figcaption className="type-label text-text-2">{caption}</figcaption>
    </figure>
  );
}

/** A wrapping row of cells. */
export function Cells({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-end gap-x-4 gap-y-4">{children}</div>
  );
}

/** The specimen on glass, over the backdrop. */
export function OnGlass({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-xl p-6">
      <Glass className="p-4">{children}</Glass>
    </Backdrop>
  );
}

/** The specimen on a plain surface, over the backdrop. */
export function OnPlain({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-xl p-6">
      <Surface className="p-4">{children}</Surface>
    </Backdrop>
  );
}

/** Both grounds, one under the other. */
export function OnBoth({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col gap-4">
      <OnGlass>{children}</OnGlass>
      <OnPlain>{children}</OnPlain>
    </div>
  );
}

/** Puts the keyboard focus on the first control inside, so a story can show focus. */
export function FocusOnMount({ children }: { children: ReactNode }) {
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    box.current
      ?.querySelector<HTMLElement>(
        "button:not(:disabled), input:not(:disabled), [tabindex='0']",
      )
      ?.focus();
  }, []);
  return (
    <span ref={box} className="contents">
      {children}
    </span>
  );
}

import { logo } from "@heem/assets/logo";
import type { ReactNode } from "react";

/**
 * A page with one message in the middle: the Heem icon, a title, a line or two
 * and the buttons.
 */
export function MessagePage(props: {
  title: string;
  /** What stands between the title and the buttons. */
  children?: ReactNode;
  buttons?: ReactNode;
}) {
  return (
    <main className="flex min-h-[100dvh] flex-col items-center justify-center gap-4 p-6 text-center">
      <img src={logo.icon} alt="" width={72} height={72} />
      <h1 className="type-title max-w-[340px] text-balance">{props.title}</h1>
      {props.children}
      {props.buttons ? (
        <div className="flex flex-wrap items-center justify-center gap-3">
          {props.buttons}
        </div>
      ) : null}
    </main>
  );
}

/** A line of such a page. */
export function MessageLine(props: {
  children: ReactNode;
  role?: "alert" | "status";
}) {
  return (
    <p
      role={props.role}
      className="type-body m-[0] max-w-[340px] text-pretty text-text-2"
    >
      {props.children}
    </p>
  );
}

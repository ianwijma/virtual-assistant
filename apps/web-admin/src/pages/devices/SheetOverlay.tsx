import { SheetLayer } from "@heem/ui";
import type { ReactNode } from "react";

/** A sheet over the whole panel: the dimmed layer fills the window. */
export function SheetOverlay(props: {
  onDismiss: () => void;
  children: ReactNode;
}) {
  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={props.onDismiss}>{props.children}</SheetLayer>
    </div>
  );
}

/** One line for a failure of a call. */
export function problemLine(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

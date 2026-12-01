import { Backdrop } from "../backdrop/Backdrop";
import { GlassModeProvider } from "../glass";
import { Launcher } from "../launcher/Launcher";
import type { ViewProps } from "./types";

/** F1: the launcher with glass drawn by CSS backdrop-filter. */
export function CssGlassView({ talk, seeThrough }: ViewProps) {
  return (
    <GlassModeProvider mode="css">
      <Launcher talk={talk} backdrop={seeThrough ? null : <Backdrop />} />
    </GlassModeProvider>
  );
}

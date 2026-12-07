import type { Decorator } from "@storybook/react-vite";
import { useEffect } from "react";

/**
 * Stills of the pointer states. The hover rules of the styles sit in
 * `@media (hover: hover)`, and the pseudo-states addon keeps that wrapper,
 * so on a screen that cannot hover (a headless browser, a touch screen)
 * a frame marked as pointed at shows nothing. This lets those rules apply
 * in a story, so a still of a state is the same everywhere. A real pointer
 * still hovers as before.
 */
function openHoverMedia() {
  const walk = (rules: CSSRuleList) => {
    for (const rule of Array.from(rules)) {
      if (rule instanceof CSSMediaRule) {
        const text = rule.media.mediaText;
        if (/hover:\s*hover/.test(text)) rule.media.mediaText = "all";
      }
      const inner = (rule as { cssRules?: CSSRuleList }).cssRules;
      if (inner?.length) walk(inner);
    }
  };
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      walk(sheet.cssRules);
    } catch {
      // A sheet from another origin cannot be read; it has no hover rules of ours.
    }
  }
}

// The addon marks a frame after the first paint. A transition would then
// still be running when a still is taken, so a marked frame does not
// animate: the state is drawn at once.
const noMotionInMarked =
  '[class*="pseudo-"], [class*="pseudo-"] * { transition: none !important; }';

function StillStates({ children }: { children: React.ReactNode }) {
  useEffect(openHoverMedia, []);
  return (
    <>
      <style>{noMotionInMarked}</style>
      {children}
    </>
  );
}

export const stillStates: Decorator = (Story) => (
  <StillStates>
    <Story />
  </StillStates>
);

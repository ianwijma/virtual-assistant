import type { Decorator } from "@storybook/react-vite";
import type { ReactNode } from "react";

/**
 * Story helper: the same specimen in the light scheme, then in the dark
 * scheme, as the approved pages draw a section. Use it with
 * `parameters: { ownScheme: true }` on the story.
 */
export function LightAndDark({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col gap-4">
      <div className="rounded-xl bg-bg p-6 text-text">{children}</div>
      <div className="dark rounded-xl bg-bg p-6 text-text">{children}</div>
    </div>
  );
}

/** A story decorator that draws the story in both schemes. */
export const inLightAndDark: Decorator = (Story) => (
  <LightAndDark>
    <Story />
  </LightAndDark>
);

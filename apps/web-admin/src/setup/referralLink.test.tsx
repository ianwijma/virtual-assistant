// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { ELEVENLABS_LINK } from "../referralLinks";
import { SpeechPane } from "./SetupScreen";

afterEach(cleanup);

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

// The pane asks the server for the models when it opens; this one has none.
const bridge = {
  request: async () => ({
    type: "models.states",
    id: 1,
    body: { models: [] },
  }),
  on: () => () => {},
} as unknown as Bridge;

test("the speech pane suggests ElevenLabs as a link", () => {
  render(
    <ReducedMotionProvider reduced={false}>
      <HeemIconProvider>
        <SpeechPane bridge={bridge} language="en" onContinue={() => {}} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  expect(
    screen.getByText("You can add a cloud voice later, such as"),
  ).toBeTruthy();
  const link = screen.getByRole("link", { name: "ElevenLabs" });
  expect(link.getAttribute("href")).toBe(ELEVENLABS_LINK.address);
  expect(link.getAttribute("target")).toBe("_blank");
  expect(screen.queryByText("Referral link") !== null).toBe(
    ELEVENLABS_LINK.isReferralAddress,
  );
});

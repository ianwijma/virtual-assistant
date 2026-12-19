// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { ELEVENLABS_REFERRAL_URL } from "../../referralLinks";
import { createFakeSpeechApi } from "./api";
import { SpeechPage } from "./SpeechPage";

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

const draftWith = (textToSpeech: string, voice: string) => ({
  settings: {
    speechToText: "local",
    textToSpeech,
    language: "en",
    voice,
    wakeSensitivity: 0.65,
  },
  devices: [],
});

function renderPage(textToSpeech: string, voice: string) {
  render(
    <ReducedMotionProvider reduced={false}>
      <HeemIconProvider>
        <SpeechPage
          speechApi={createFakeSpeechApi()}
          initialDraft={draftWith(textToSpeech, voice)}
        />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}

test("the ElevenLabs link and its referral mark show when an ElevenLabs voice is chosen", async () => {
  renderPage("elevenlabs", "rachel");
  const link = await screen.findByRole("link", {
    name: "Get an ElevenLabs key",
  });
  expect(link.getAttribute("href")).toBe(ELEVENLABS_REFERRAL_URL);
  expect(link.getAttribute("target")).toBe("_blank");
  expect(screen.getByText("Referral link")).toBeTruthy();
});

test("the link does not show for another voice", async () => {
  renderPage("kokoro", "heart");
  await screen.findByText("Household voice");
  expect(screen.queryByText("Get an ElevenLabs key")).toBeNull();
  expect(screen.queryByText("Referral link")).toBeNull();
});

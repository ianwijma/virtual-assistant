// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { ReferralLink } from "../../ReferralLink";
import { ELEVENLABS_LINK } from "../../referralLinks";
import { interruptionTexts } from "../../turnTaking/turnTaking";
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
    wakeSensitivity: 0.35,
    turnEndMs: 600,
    interruption: interruptionTexts(undefined),
    keepWrongMatchClips: true,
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

test("the ElevenLabs link shows when an ElevenLabs voice is chosen", async () => {
  renderPage("elevenlabs", "elevenlabs:rachel");
  const link = await screen.findByRole("link", {
    name: "Get an ElevenLabs key",
  });
  expect(link.getAttribute("href")).toBe(ELEVENLABS_LINK.address);
  expect(link.getAttribute("target")).toBe("_blank");
  expect(screen.queryByText("Referral link") !== null).toBe(
    ELEVENLABS_LINK.isReferralAddress,
  );
});

test("the mark follows whether the address is a referral address", () => {
  const { unmount } = render(
    <ReferralLink href="https://example.org" isReferralAddress={true}>
      A link
    </ReferralLink>,
  );
  expect(screen.getByText("Referral link")).toBeTruthy();
  unmount();
  render(
    <ReferralLink href="https://example.org" isReferralAddress={false}>
      A link
    </ReferralLink>,
  );
  expect(screen.queryByText("Referral link")).toBeNull();
});

test("the link does not show for another voice", async () => {
  renderPage("kokoro", "heart");
  await screen.findByText("Household voice");
  expect(screen.queryByText("Get an ElevenLabs key")).toBeNull();
  expect(screen.queryByText("Referral link")).toBeNull();
});

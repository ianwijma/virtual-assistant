// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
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

async function openPage() {
  const speechApi = createFakeSpeechApi();
  const savedKey = vi.spyOn(speechApi, "saveCompanyKey");
  const user = userEvent.setup();
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SpeechPage speechApi={speechApi} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  const choose = async (name: RegExp) => {
    await user.click(
      await screen.findByRole("combobox", { name: /^Speech to text/ }),
    );
    await user.click(await screen.findByRole("option", { name }));
  };
  return { speechApi, savedKey, user, choose };
}

test("the page says what a company is sent, only while it is chosen", async () => {
  const { choose } = await openPage();
  await choose(/^ElevenLabs/);
  expect(
    await screen.findByText(/is sent to ElevenLabs as sound/),
  ).toBeTruthy();
  // Only ElevenLabs is given the names. Its key is under "Cloud voices".
  expect(screen.getByText(/The names of the people/)).toBeTruthy();
  expect(screen.queryByLabelText("ElevenLabs key")).toBeNull();
  await choose(/^Deepgram/);
  expect(await screen.findByText(/is sent to Deepgram as sound/)).toBeTruthy();
  expect(screen.queryByText(/The names of the people/)).toBeNull();
  await choose(/^Moonshine/);
  expect(screen.queryByText(/as sound/)).toBeNull();
});

test("a company without a key takes one, and it is saved with the choice", async () => {
  const { speechApi, savedKey, user, choose } = await openPage();
  await choose(/^Deepgram/);
  await screen.findByText(/Deepgram has no key/);
  await user.type(screen.getByLabelText("Deepgram key"), "secret");
  await user.click(screen.getByRole("button", { name: /Save/ }));
  await waitFor(() => expect(savedKey).toHaveBeenCalled());
  expect(savedKey.mock.calls[0]?.[0].keySecretName).toBe("deepgram_api_key");
  expect(savedKey.mock.calls[0]?.[1]).toBe("secret");
  await waitFor(() =>
    expect(screen.queryByText(/Deepgram has no key/)).toBeNull(),
  );
  expect((await speechApi.settings()).speechToText).toBe("deepgram");
});

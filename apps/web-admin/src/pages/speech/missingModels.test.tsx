// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, Envelope, ModelState } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createFakeSpeechApi, type SpeechApi } from "./api";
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

const VOICE_ID = "en_US-ljspeech-medium";

const models = (stage: ModelState["stage"]): ModelState[] =>
  (
    [
      ["moonshine-tiny-en-int8", "speech_to_text", "Moonshine"],
      ["piper-en-us-ljspeech-medium", "voice", "Piper voice"],
    ] as const
  ).map(([model_key, model_kind, display_name]) => ({
    model_key,
    model_kind,
    display_name,
    publisher_name: "A publisher",
    publisher_link: "https://example.com",
    licence_name: "public-domain",
    byte_count: 63_000_000,
    stage,
  }));

/** A server with the given models; `move` pushes their next state. */
function server(first: ModelState["stage"]) {
  let states = models(first);
  const sent: string[] = [];
  let push = (_body: unknown) => {};
  const bridge = {
    request: async (type: string): Promise<Envelope> => {
      sent.push(type);
      push({ models: states });
      return { type: "models.states", id: 1, body: { models: states } };
    },
    on: (type: string, listener: (body: unknown) => void) => {
      if (type === "models.states") push = listener;
      return () => {};
    },
  } as unknown as Bridge;
  const speechApi: SpeechApi = {
    ...createFakeSpeechApi(),
    voices: async () =>
      states[1]?.stage.type === "installed"
        ? [
            {
              voiceId: VOICE_ID,
              name: VOICE_ID,
              providerName: "local",
              language: "en",
              installed: true,
            },
          ]
        : [],
  };
  const move = (stage: ModelState["stage"]) =>
    act(() => {
      states = models(stage);
      push({ models: states });
    });
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SpeechPage speechApi={speechApi} bridge={bridge} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  return { sent, move };
}

/** Opens the voice selector on the voices of this server. */
async function openVoices() {
  const user = userEvent.setup();
  await user.click(await screen.findByLabelText("Household voice"));
  await user.click(screen.getByRole("button", { name: /On this server/ }));
  return user;
}

const DOWNLOAD_VOICE = { name: "Download ljspeech, 63 MB" };

test("missing models offer the download on both rows, show progress and go when installed", async () => {
  const { sent, move } = server({ type: "not_installed" });
  expect(await screen.findByText("Missing")).toBeTruthy();
  const user = await openVoices();
  expect(screen.getByText("Public domain · 63 MB")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Play/ })).toBeNull();
  await user.click(screen.getByRole("button", DOWNLOAD_VOICE));
  await waitFor(() => expect(sent).toContain("models.download"));

  move({ type: "downloading", percent: 40 });
  expect(screen.getByText("Downloading 40%")).toBeTruthy();
  expect(
    screen
      .getByRole("progressbar", { name: "Downloading ljspeech" })
      .getAttribute("aria-valuenow"),
  ).toBe("40");

  move({ type: "installed" });
  expect(screen.queryByText("Missing")).toBeNull();
  // The voice list is asked for again, without a reload.
  expect(
    await screen.findByRole("button", { name: `Play ${VOICE_ID}` }),
  ).toBeTruthy();
  expect(screen.queryByRole("button", DOWNLOAD_VOICE)).toBeNull();
});

test("a failed download says so on both rows, and Retry asks again", async () => {
  const { sent } = server({ type: "failed", reason: "bad checksum" });
  const retries = await screen.findAllByRole("button", { name: "Retry" });
  expect(retries).toHaveLength(2);
  expect(screen.getAllByRole("alert")).toHaveLength(2);
  const user = userEvent.setup();
  for (const retry of retries) await user.click(retry);
  expect(sent.filter((type) => type === "models.download")).toHaveLength(2);
});

test("with every model in place the page offers nothing", async () => {
  server({ type: "installed" });
  await openVoices();
  expect(screen.queryByText("Missing")).toBeNull();
  expect(screen.queryByRole("button", { name: /Download|Retry/ })).toBeNull();
});

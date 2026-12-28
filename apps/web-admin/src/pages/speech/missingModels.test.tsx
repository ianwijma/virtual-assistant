// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, Envelope, ModelState, ParakeetState } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { CONNECTION_LOST } from "../../models/modelStates";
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

/**
 * A server with the given models; `move` pushes their next state. With
 * `alwaysListed` it lists the voice also while its model is not installed.
 */
function server(first: ModelState["stage"], alwaysListed = false) {
  let states = models(first);
  const sent: string[] = [];
  const listeners = new Map<string, Set<(body: unknown) => void>>();
  const emit = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) listener(body);
  };
  // A fresh list each time, as from the wire.
  const push = () => emit("models.states", { models: [...states] });
  // A lost connection: a download request fails, a voice list never comes.
  const connection = { lost: false };
  // How many voice lists held the installed voice, and how many never came.
  const answered = { installed: 0, interrupted: 0 };
  const bridge = {
    request: async (type: string): Promise<Envelope> => {
      sent.push(type);
      if (connection.lost) throw new Error(CONNECTION_LOST);
      push();
      return { type: "models.states", id: 1, body: { models: states } };
    },
    on: (type: string, listener: (body: unknown) => void) => {
      const own = listeners.get(type) ?? new Set();
      listeners.set(type, own.add(listener));
      return () => own.delete(listener);
    },
  } as unknown as Bridge;
  const speechApi: SpeechApi = {
    ...createFakeSpeechApi(),
    voiceList: async () => {
      if (connection.lost) {
        answered.interrupted += 1;
        return new Promise(() => {});
      }
      if (!alwaysListed && states[1]?.stage.type !== "installed")
        return { voices: [], companies: [], writers: [] };
      answered.installed += 1;
      return {
        voices: [
          {
            voiceId: VOICE_ID,
            name: "ljspeech",
            providerName: "local",
            language: "en",
            installed: true,
          },
        ],
        companies: [],
        writers: [],
      };
    },
  };
  const reconnect = () =>
    act(async () => {
      connection.lost = false;
      emit("session.welcome", {});
    });
  const move = (stage: ModelState["stage"]) =>
    act(() => {
      states = models(stage);
      push();
    });
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SpeechPage speechApi={speechApi} bridge={bridge} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  return { sent, move, connection, reconnect, answered };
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
    await screen.findByRole("button", { name: "Play ljspeech" }),
  ).toBeTruthy();
  expect(screen.queryByRole("button", DOWNLOAD_VOICE)).toBeNull();
});

test("after a switch to Parakeet the page asks for the models again", async () => {
  const { sent } = server({ type: "installed" });
  const user = userEvent.setup();
  await user.click(
    await screen.findByRole("combobox", { name: /^Speech to text/ }),
  );
  await user.click(await screen.findByRole("option", { name: /^Parakeet/ }));
  expect(screen.getByText(/Nothing leaves this server/)).toBeTruthy();
  const listed = () => sent.filter((type) => type === "models.list").length;
  expect(listed()).toBe(1);
  await user.click(screen.getByRole("button", { name: /Save/ }));
  await waitFor(() => expect(listed()).toBe(2));
});

test("while Parakeet loads the page asks on, and says why it failed", async () => {
  const states: ParakeetState[] = [
    { type: "not_ready" },
    { type: "not_ready" },
    { type: "failed", reason: "Parakeet needs more memory." },
  ];
  const fake = createFakeSpeechApi();
  await fake.saveSettings(await fake.settings(), {
    ...(await fake.settings()),
    speechToText: "parakeet",
  });
  const speechApi: SpeechApi = {
    ...fake,
    voiceList: async () => ({
      ...(await fake.voiceList()),
      parakeet: states.length > 1 ? states.shift() : states[0],
    }),
  };
  const [model] = models({ type: "installed" });
  const parakeet = { ...model, model_key: "parakeet-tdt-0.6b-v3-int8" };
  const bridge = {
    request: async () => ({ type: "models.states", id: 1, body: {} }),
    on: (type: string, listener: (body: unknown) => void) => {
      if (type === "models.states") listener({ models: [parakeet] });
      return () => {};
    },
  } as unknown as Bridge;
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SpeechPage speechApi={speechApi} bridge={bridge} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  expect(
    await screen.findByText(/needs more memory/, {}, { timeout: 4000 }),
  ).toBeTruthy();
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

test("a missing voice offers only its download: it is not chosen or starred", async () => {
  server({ type: "not_installed" });
  await screen.findByText("Missing");
  await openVoices();
  // It is the saved household voice: it still shows as chosen.
  const row = document.querySelector("[data-selector-row][data-chosen]");
  expect(row?.textContent).toContain("ljspeech");
  expect(
    [...(row?.querySelectorAll("button") ?? [])].map((one) =>
      one.getAttribute("aria-label"),
    ),
  ).toEqual([DOWNLOAD_VOICE.name]);
});

test("a listed voice whose model is not complete offers its download", async () => {
  server({ type: "not_installed" }, true);
  await screen.findByText("Missing");
  await openVoices();
  expect(screen.getAllByRole("button", DOWNLOAD_VOICE)).toHaveLength(1);
  expect(screen.queryByRole("button", { name: /^Play/ })).toBeNull();
});

test("the voice list is asked for again after a reconnect", async () => {
  const { move, connection, reconnect, answered } = server({
    type: "not_installed",
  });
  await screen.findByText("Missing");
  connection.lost = true;
  move({ type: "installed" });
  await waitFor(() => expect(answered.interrupted).toBe(1));
  expect(answered.installed).toBe(0);
  await reconnect();
  await waitFor(() => expect(answered.installed).toBe(1));
});

test("the error of a lost download request goes when states arrive again", async () => {
  const { connection, reconnect } = server({ type: "not_installed" });
  const download = await screen.findByRole("button", { name: "Download" });
  connection.lost = true;
  await userEvent.setup().click(download);
  expect(await screen.findByText(CONNECTION_LOST)).toBeTruthy();
  await reconnect();
  await waitFor(() => expect(screen.queryByText(CONNECTION_LOST)).toBeNull());
});

test("with every model in place the page offers nothing", async () => {
  server({ type: "installed" });
  await openVoices();
  expect(screen.queryByText("Missing")).toBeNull();
  expect(screen.queryByRole("button", { name: /Download|Retry/ })).toBeNull();
});

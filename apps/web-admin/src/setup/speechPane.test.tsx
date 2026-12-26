// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, Envelope, ModelState } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { CONNECTION_LOST, unlessLost } from "../models/modelStates";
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

const model = (
  model_key: string,
  display_name: string,
  stage: ModelState["stage"],
): ModelState => ({
  model_key,
  model_kind: "voice",
  display_name,
  publisher_name: "A publisher",
  publisher_link: "https://example.com",
  licence_name: "MIT",
  byte_count: 50_000_000,
  stage,
});

/**
 * A bridge that records the requests. `models.list` and `models.download` are
 * answered with `states`, the way the server does: as the answer and as a push.
 */
function fakeBridge(
  states: () => ModelState[],
  /** Holds the answer to a request until the promise it gives is settled. */
  hold?: (type: string) => Promise<void> | undefined,
) {
  const sent: string[] = [];
  const listeners = new Map<string, (body: unknown) => void>();
  const push = () => listeners.get("models.states")?.({ models: states() });
  const emit = (type: string, body: unknown) => listeners.get(type)?.(body);
  const bridge = {
    request: async (type: string): Promise<Envelope> => {
      sent.push(type);
      await hold?.(type);
      if (type === "models.list" || type === "models.download") {
        push();
        return { type: "models.states", id: 1, body: { models: states() } };
      }
      return { type: "setup.saved", id: 1, body: {} };
    },
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, listener);
      return () => listeners.delete(type);
    },
  } as unknown as Bridge;
  return { bridge, sent, push, emit };
}

const show = (bridge: Bridge, onContinue: () => void) =>
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SpeechPane bridge={bridge} language="en" onContinue={onContinue} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );

const NO_CONNECTION = {
  type: "failed",
  reason:
    "the download failed: error sending request for url (https://example.com/voice.onnx)",
} as const;

test("a failed download shows Retry and Skip for now; both save the settings first, Skip waits while Retry is pending", async () => {
  const states = [
    model("a", "Moonshine", { type: "installed" }),
    model("b", "Piper voice", NO_CONNECTION),
  ];
  let release = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const { bridge, sent } = fakeBridge(
    () => states,
    (type) => (type === "models.download" ? gate : undefined),
  );
  const onContinue = vi.fn();
  show(bridge, onContinue);

  // A sentence to act on, not the server's reason.
  await screen.findByText(/No connection to the download server/);
  expect(screen.queryByText(/error sending request/)).toBeNull();
  expect(screen.getByText("The download stopped.")).toBeTruthy();
  expect(screen.getByText(/Could not download Piper voice\./)).toBeTruthy();
  // The size stays next to the status.
  expect(screen.getByText("Done ·")).toBeTruthy();
  expect(screen.getByText("Failed ·")).toBeTruthy();

  // The step opened with the failure already there: Retry still saves first.
  await userEvent.click(screen.getByRole("button", { name: "Retry" }));
  await waitFor(() => expect(sent).toContain("models.download"));
  expect(sent.indexOf("setup.speech")).toBeLessThan(
    sent.indexOf("models.download"),
  );
  expect(onContinue).not.toHaveBeenCalled();

  // While the request is pending, Skip cannot be used.
  const skip = screen.getByRole("button", { name: "Skip for now" });
  expect((skip as HTMLButtonElement).disabled).toBe(true);
  release();
  await waitFor(() => expect((skip as HTMLButtonElement).disabled).toBe(false));

  await userEvent.click(skip);
  await waitFor(() => expect(onContinue).toHaveBeenCalledTimes(1));
  // Saved once, not again for Skip.
  expect(sent.filter((type) => type === "setup.speech")).toHaveLength(1);
});

test("a request nobody answers ends in the lost-connection line", async () => {
  const bridge = { on: () => () => {} } as unknown as Bridge;
  await expect(
    unlessLost(bridge, () => new Promise<never>(() => {}), 20),
  ).rejects.toThrow(CONNECTION_LOST);
});

test("Continue downloads the models and the step goes on when every model is in place", async () => {
  let states = [
    model("a", "Moonshine", { type: "not_installed" }),
    model("b", "Piper voice", { type: "not_installed" }),
  ];
  const { bridge, sent, push } = fakeBridge(() => states);
  const onContinue = vi.fn();
  show(bridge, onContinue);

  await screen.findByText("Moonshine");
  expect(screen.queryByRole("progressbar")).toBeNull();

  states = [
    model("a", "Moonshine", { type: "downloading", percent: 0 }),
    model("b", "Piper voice", { type: "downloading", percent: 0 }),
  ];
  await userEvent.click(screen.getByRole("button", { name: "Continue" }));
  await waitFor(() => expect(sent).toContain("models.download"));
  expect(sent.indexOf("setup.speech")).toBeLessThan(
    sent.indexOf("models.download"),
  );
  expect(screen.getAllByRole("progressbar")).toHaveLength(2);
  expect(onContinue).not.toHaveBeenCalled();

  states = [
    model("a", "Moonshine", { type: "installed" }),
    model("b", "Piper voice", { type: "downloading", percent: 40 }),
  ];
  act(push);
  expect(onContinue).not.toHaveBeenCalled();

  states = [
    model("a", "Moonshine", { type: "installed" }),
    model("b", "Piper voice", { type: "installed" }),
  ];
  act(push);
  await waitFor(() => expect(onContinue).toHaveBeenCalledTimes(1));
});

test("the models are listed again when the connection comes back", async () => {
  let states = [
    model("a", "Moonshine", { type: "downloading", percent: 10 }),
    model("b", "Piper voice", { type: "downloading", percent: 10 }),
  ];
  const { bridge, sent, emit } = fakeBridge(() => states);
  show(bridge, vi.fn());

  // The button shows the overall percentage, and Back is there but disabled.
  await screen.findByRole("button", { name: "Downloading 10%" });
  expect(sent.filter((type) => type === "models.list")).toHaveLength(1);

  // The download ended while the connection was down.
  states = [
    model("a", "Moonshine", { type: "installed" }),
    model("b", "Piper voice", { type: "installed" }),
  ];
  act(() => emit("session.welcome", {}));
  await screen.findByRole("button", { name: "Continue" });
  expect(sent.filter((type) => type === "models.list")).toHaveLength(2);
});

test("Retry goes on to the next step when the models come in place, also after a reload", async () => {
  const stopped = [
    model("a", "Moonshine", { type: "installed" }),
    model("b", "Piper voice", NO_CONNECTION),
  ];
  const done = [
    model("a", "Moonshine", { type: "installed" }),
    model("b", "Piper voice", { type: "installed" }),
  ];
  const fake = fakeBridge(() =>
    fake.sent.includes("models.download") ? done : stopped,
  );
  const onContinue = vi.fn();
  show(fake.bridge, onContinue);

  await userEvent.click(await screen.findByRole("button", { name: "Retry" }));
  await waitFor(() => expect(onContinue).toHaveBeenCalledTimes(1));
});

// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, Envelope, ModelState } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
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
function fakeBridge(states: () => ModelState[]) {
  const sent: string[] = [];
  const listeners = new Map<string, (body: unknown) => void>();
  const push = () => listeners.get("models.states")?.({ models: states() });
  const bridge = {
    request: async (type: string): Promise<Envelope> => {
      sent.push(type);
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
  return { bridge, sent, push };
}

const show = (bridge: Bridge, onContinue: () => void) =>
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SpeechPane bridge={bridge} language="en" onContinue={onContinue} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );

test("a failed download shows Retry and Skip for now; Skip goes on, Retry asks again", async () => {
  const states = [
    model("a", "Moonshine", { type: "installed" }),
    model("b", "Piper voice", { type: "failed", reason: "No connection." }),
  ];
  const { bridge, sent } = fakeBridge(() => states);
  const onContinue = vi.fn();
  show(bridge, onContinue);

  await screen.findByText("No connection.");
  expect(screen.getByText("The download stopped.")).toBeTruthy();
  expect(screen.getByText("Could not download Piper voice.")).toBeTruthy();

  await userEvent.click(screen.getByRole("button", { name: "Retry" }));
  await waitFor(() => expect(sent).toContain("models.download"));
  expect(onContinue).not.toHaveBeenCalled();

  await userEvent.click(screen.getByRole("button", { name: "Skip for now" }));
  expect(onContinue).toHaveBeenCalledTimes(1);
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

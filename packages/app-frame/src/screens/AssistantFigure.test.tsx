// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AssistantFigure } from "./AssistantFigure";

// The player and the package are stand-ins: jsdom draws no WebGL.
const view = vi.hoisted(() => ({
  canDraw: true,
  drawsAtOnce: true,
  drawFirstFrame: () => {},
  hasPicture: true,
  tries: 0,
  disposed: 0,
  picturesFor: [] as Record<string, string>[],
}));

vi.mock("@heem/figure-view", () => ({
  VOICE_SAMPLE_RATE_HZ: 24_000,
  createDrivePlayer: async (
    _canvas: HTMLCanvasElement,
    _url: string,
    _figure: unknown,
    _options: unknown,
    onFrameDrawn: () => void,
  ) => {
    view.tries++;
    if (!view.canDraw) throw new Error("no WebGL");
    if (view.drawsAtOnce) onFrameDrawn();
    else view.drawFirstFrame = onFrameDrawn;
    return {
      setRest: () => {},
      setChoices: async () => {},
      dispose: () => view.disposed++,
    };
  },
  readStillPicture: async (_url: string, choices: Record<string, string>) => {
    view.picturesFor.push(choices);
    return view.hasPicture ? new Blob(["picture"]) : null;
  },
}));
vi.mock("./lastVoiceState", () => ({ followVoiceState: () => () => {} }));

const bridge = {
  on: () => () => {},
  request: async () => ({
    body: {
      figure: {
        figure_id: "axolotl",
        figure_version: "1",
        package_hash: "hash",
        choices: { colour: "gold" },
      },
      package_base64: "",
    },
  }),
} as unknown as Bridge;

const settle = () => act(() => vi.advanceTimersByTimeAsync(0));

async function show(props: { faceSize?: number } = {}) {
  const { container } = render(
    <AssistantFigure bridge={bridge} assistantId="mira" {...props} />,
  );
  // The code of the view and its picture are each loaded on their own.
  for (let i = 0; i < 5; i++) await settle();
  return {
    canvas: () => container.querySelector("canvas") as HTMLCanvasElement,
    picture: () => container.querySelector("img[data-figure-still]"),
    shape: () => container.querySelector("div.rounded-full"),
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  Object.assign(view, {
    canDraw: true,
    drawsAtOnce: true,
    hasPicture: true,
    tries: 0,
    disposed: 0,
    picturesFor: [],
  });
  URL.createObjectURL = () => "blob:made";
  URL.revokeObjectURL = () => {};
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("the still picture of the choices stands in when the figure cannot be drawn", async () => {
  view.canDraw = false;
  const { canvas, picture, shape } = await show();
  expect(view.picturesFor).toEqual([{ colour: "gold" }]);
  expect(picture()?.getAttribute("alt")).toBe("");
  expect(shape()).toBeNull();
  expect(canvas().style.visibility).toBe("hidden");

  // It is not tried again by itself, only when the page is shown again.
  await act(() => vi.advanceTimersByTimeAsync(60_000));
  expect(view.tries).toBe(1);
  view.canDraw = true;
  act(() => void document.dispatchEvent(new Event("visibilitychange")));
  for (let i = 0; i < 5; i++) await settle();
  expect(view.tries).toBe(2);
  expect(picture()).toBeNull();
  expect(canvas().getAttribute("data-figure-drawn")).toBe("true");
  expect(canvas().style.visibility).toBe("");
});

test("the still picture stands there until the first frame, and has no mark of the canvas", async () => {
  view.drawsAtOnce = false;
  const { canvas, picture } = await show();
  const loading = canvas();
  expect(picture()).not.toBeNull();
  expect(picture()?.hasAttribute("data-assistant-id")).toBe(false);
  expect(picture()?.hasAttribute("data-figure-package")).toBe(false);
  expect(loading.getAttribute("data-assistant-id")).toBe("mira");
  expect(loading.getAttribute("data-figure-package")).toBe("blob:made");
  expect(loading.hasAttribute("data-figure-drawn")).toBe(false);
  expect(loading.style.visibility).toBe("hidden");

  // A page that comes into sight meanwhile does not start the load again.
  act(() => void document.dispatchEvent(new Event("visibilitychange")));
  await settle();
  expect(view.tries).toBe(1);

  act(() => view.drawFirstFrame());
  expect(picture()).toBeNull();
  expect(canvas()).toBe(loading);
  expect(loading.getAttribute("data-figure-drawn")).toBe("true");
  expect(loading.style.visibility).toBe("");
});

test("the soft shape stands in for a package without a picture, and the face has its circle", async () => {
  view.canDraw = false;
  const face = await show({ faceSize: 44 });
  expect(face.picture()?.parentElement?.className).toContain("rounded-full");
  cleanup();

  view.hasPicture = false;
  const whole = await show();
  expect(whole.picture()).toBeNull();
  expect(whole.shape()).not.toBeNull();
});

test("a lost context shows the still picture until the figure is drawn again", async () => {
  const { canvas, picture } = await show();
  expect(picture()).toBeNull();
  const lostCanvas = canvas();

  const lost = new Event("webglcontextlost", { cancelable: true });
  act(() => void lostCanvas.dispatchEvent(lost));
  for (let i = 0; i < 5; i++) await settle();
  expect(lost.defaultPrevented).toBe(true);
  expect(view.disposed).toBe(1);
  expect(picture()).not.toBeNull();

  // The try comes some time after the one before, never at once.
  act(() => void lostCanvas.dispatchEvent(new Event("webglcontextrestored")));
  await act(() => vi.advanceTimersByTimeAsync(5_000));
  expect(view.tries).toBe(1);
  await act(() => vi.advanceTimersByTimeAsync(5_000));
  for (let i = 0; i < 5; i++) await settle();
  expect(view.tries).toBe(2);
  expect(canvas()).not.toBe(lostCanvas);
  expect(picture()).toBeNull();
});

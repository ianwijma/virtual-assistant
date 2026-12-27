import { afterEach, beforeEach, expect, it, vi } from "vitest";

// The core and the view are stand-ins: only the timing of the frames is tested.
const core = vi.hoisted(() => ({
  asleep: false,
  ringing: false,
  steps: 0,
  missedSeconds: 0,
}));

vi.mock("#heem-figure-wasm", () => ({
  default: async () => {},
  DriveHandle: class {
    modelBytes = () => new Uint8Array();
    hiddenParts = () => [];
    texturedMaterials = () => [];
    stateNames = () => [];
    setHeardLoudness = () => {};
    setAsleep = (asleep: boolean) => {
      core.asleep = asleep;
    };
    setVoiceState = (json: string) => {
      core.ringing = JSON.parse(json).state === "ringing";
    };
    sleepsSoundly = () => core.asleep && !core.ringing;
    passMissedTime = (seconds: number) => {
      core.missedSeconds += seconds;
    };
    step = () => {
      core.steps++;
      return "{}";
    };
    free = () => {};
  },
}));
vi.mock("../figure-view", () => ({
  FigureView: class {
    load = async () => {};
    setLook = async () => {};
    applyPose = () => {};
    update = () => {};
    dispose = () => {};
  },
}));

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("document", { hidden: false });
  vi.stubGlobal("window", {
    addEventListener: () => {},
    removeEventListener: () => {},
  });
  vi.stubGlobal("requestAnimationFrame", (run: (nowMs: number) => void) =>
    setTimeout(() => run(performance.now()), 16),
  );
  vi.stubGlobal("cancelAnimationFrame", clearTimeout);
  vi.stubGlobal("fetch", async () => new Response(new Uint8Array()));
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** The frames drawn in the next two seconds. */
function framesInTwoSeconds(): number {
  const before = core.steps;
  vi.advanceTimersByTime(2000);
  return core.steps - before;
}

it("draws a sleeping figure slowly, a hidden one never, and an awake one at full rate", async () => {
  const { createDrivePlayer } = await import("./drive-player");
  const player = await createDrivePlayer(
    {} as HTMLCanvasElement,
    "figure.zip",
    null,
  );
  expect(framesInTwoSeconds()).toBeGreaterThan(50);

  player.setRest("asleep");
  vi.advanceTimersByTime(100);
  const asleep = framesInTwoSeconds();
  expect(asleep).toBeGreaterThan(5);
  expect(asleep).toBeLessThanOrEqual(10);

  // Ringing wakes it, and it sleeps on afterwards.
  player.setVoiceState({ state: "ringing" });
  expect(framesInTwoSeconds()).toBeGreaterThan(50);
  player.setVoiceState({ state: "idle" });
  vi.advanceTimersByTime(100);
  expect(framesInTwoSeconds()).toBeLessThanOrEqual(10);

  player.setRest("hidden");
  expect(framesInTwoSeconds()).toBe(0);
  player.setRest("awake");
  expect(framesInTwoSeconds()).toBeGreaterThan(50);

  player.dispose();
  expect(framesInTwoSeconds()).toBe(0);
});

it("tells the core how long the page was hidden, for a flight to end in time", async () => {
  const { createDrivePlayer } = await import("./drive-player");
  core.asleep = false;
  const player = await createDrivePlayer(
    {} as HTMLCanvasElement,
    "figure.zip",
    null,
  );
  vi.advanceTimersByTime(500);
  core.missedSeconds = 0;
  vi.stubGlobal("document", { hidden: true });
  vi.advanceTimersByTime(10_000);
  expect(core.missedSeconds).toBe(0);
  vi.stubGlobal("document", { hidden: false });
  vi.advanceTimersByTime(100);
  expect(core.missedSeconds).toBeGreaterThan(9.9);
  expect(core.missedSeconds).toBeLessThan(10.2);
  player.dispose();
});

import { afterEach, expect, test, vi } from "vitest";
import {
  canChoose,
  type FoundServer,
  firstChoosable,
  watchServers,
} from "./serverSearch";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

afterEach(() => vi.unstubAllGlobals());

test("a new search starts only after the stops of all earlier ones are done", async () => {
  vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
  const finishStops: (() => void)[] = [];
  invoke.mockImplementation((command: string) =>
    command === "discovery_stop"
      ? new Promise<void>((resolve) => finishStops.push(resolve))
      : Promise.resolve(),
  );
  const starts = () =>
    invoke.mock.calls.filter(([command]) => command === "discovery_start")
      .length;
  const settle = () => new Promise((resolve) => setTimeout(resolve));

  const stopFirst = watchServers(false, vi.fn(), vi.fn());
  await settle();
  expect(starts()).toBe(1);
  stopFirst();
  const stopSecond = watchServers(false, vi.fn(), vi.fn());
  await settle();
  stopSecond();
  watchServers(false, vi.fn(), vi.fn());

  // The second stop is done before the first.
  finishStops[1]?.();
  await settle();
  expect(starts()).toBe(1);

  finishStops[0]?.();
  await settle();
  expect(starts()).toBe(2);
});

function server(address: string, protocolCompatible: boolean): FoundServer {
  return {
    householdName: "Home",
    address,
    fingerprint: "fp",
    protocolCompatible,
  };
}

test("a server that needs an update cannot be chosen, and is never picked first", () => {
  const old = server("old.local", false);
  const current = server("new.local", true);
  expect(canChoose(old)).toBe(false);
  expect(canChoose(current)).toBe(true);
  expect(firstChoosable([old, current])).toBe(current);
  expect(firstChoosable([old])).toBeUndefined();
});

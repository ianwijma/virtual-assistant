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

test("a new search starts only after the stop of the last one is done", async () => {
  vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
  let finishStop = () => {};
  invoke.mockImplementation((command: string) =>
    command === "discovery_stop"
      ? new Promise<void>((resolve) => {
          finishStop = resolve;
        })
      : Promise.resolve(),
  );
  const commands = () => invoke.mock.calls.map(([command]) => command);
  const settle = () => new Promise((resolve) => setTimeout(resolve));

  const stopFirst = watchServers(false, vi.fn(), vi.fn());
  await settle();
  stopFirst();
  watchServers(false, vi.fn(), vi.fn());
  await settle();
  expect(commands()).toEqual(["discovery_start", "discovery_stop"]);

  finishStop();
  await settle();
  expect(commands().at(-1)).toBe("discovery_start");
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

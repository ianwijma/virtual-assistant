import { expect, test, vi } from "vitest";
import { deviceCapabilities } from "./capabilities";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

test("the capabilities are those the app states, and outside it a screen and typing", async () => {
  const stated = {
    screen: true,
    text_input: true,
    a2ui_catalog: 2,
    window_control: false,
  };
  invoke.mockResolvedValueOnce(stated);
  expect(await deviceCapabilities()).toEqual(stated);
  expect(invoke).toHaveBeenCalledExactlyOnceWith("device_capabilities");

  invoke.mockRejectedValueOnce(new Error("no app"));
  expect(await deviceCapabilities()).toEqual({
    screen: true,
    text_input: true,
  });
});

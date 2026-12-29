// @vitest-environment jsdom
import { afterEach, expect, test, vi } from "vitest";
import { tauriKiosk } from "./kiosk";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn(async () => {}) }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

afterEach(() => {
  window.HeemKiosk = undefined;
});

test("the shell holds the tablet, and the app lets it leave", async () => {
  // A computer has no such shell.
  tauriKiosk.hold();
  const hold = vi.fn();
  window.HeemKiosk = { hold };
  tauriKiosk.hold();
  expect(hold).toHaveBeenCalledTimes(1);
  expect(invoke).not.toHaveBeenCalled();

  await tauriKiosk.leave();
  expect(invoke).toHaveBeenLastCalledWith("leave_kiosk");
  await tauriKiosk.leaveIfSwitchedOff();
  expect(invoke).toHaveBeenLastCalledWith("leave_kiosk_if_switched_off");
});

import { expect, test, vi } from "vitest";
import { tauriFullScreen } from "./fullScreen";

const shown = vi.hoisted(() => ({ full: false }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    setFullscreen: async (full: boolean) => {
      shown.full = full;
    },
    isFullscreen: async () => shown.full,
  }),
}));

test("the window is set full screen and back, and switched", async () => {
  tauriFullScreen.set(true);
  await vi.waitFor(() => expect(shown.full).toBe(true));
  tauriFullScreen.set(false);
  await vi.waitFor(() => expect(shown.full).toBe(false));
  tauriFullScreen.toggle();
  await vi.waitFor(() => expect(shown.full).toBe(true));
  tauriFullScreen.toggle();
  await vi.waitFor(() => expect(shown.full).toBe(false));
});

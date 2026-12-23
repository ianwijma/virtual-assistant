import type { Bridge } from "@heem/bridge";
import { expect, test, vi } from "vitest";
import { register } from "./pairing";

const stated = {
  screen: true,
  text_input: true,
  a2ui_catalog: 2,
  window_control: false,
};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (command: string) => {
    if (command !== "device_capabilities") throw new Error(command);
    return stated;
  },
}));

test("a registration states exactly what the app states when it connects", async () => {
  const request = vi.fn(async (_type: string, _body: unknown) => ({
    type: "signin.waiting",
    id: 1,
    body: {},
  }));
  await register({ request } as unknown as Bridge, {
    kind: "personal",
    deviceName: "Desk",
  });
  expect(request.mock.calls[0]?.[1]).toMatchObject({ capabilities: stated });
});

import type { Bridge } from "@heem/bridge";
import { expect, test, vi } from "vitest";
import { register } from "./pairing";

const stated = {
  screen: true,
  text_input: true,
  a2ui_catalog: 2,
  window_control: false,
};

test("a registration states exactly what the app states when it connects", async () => {
  const request = vi.fn(async (_type: string, _body: unknown) => ({
    type: "signin.granted",
    id: 1,
    body: {},
  }));
  const device = {
    capabilities: async () => stated,
    registrationForm: () => "web_app" as const,
  };
  await register({ request } as unknown as Bridge, device, {
    kind: "personal",
    deviceName: "Desk",
  });
  expect(request.mock.calls[0]?.[1]).toMatchObject({
    form: "web_app",
    capabilities: stated,
  });
});

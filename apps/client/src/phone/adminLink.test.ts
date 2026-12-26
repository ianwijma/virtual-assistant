import type { Bridge, Envelope } from "@heem/bridge";
import { expect, it, vi } from "vitest";
import { openAdminPanel } from "./adminLink";

function bridgeReplying(type: string, body: unknown) {
  return {
    async request(): Promise<Envelope> {
      return { type, id: 2, re: 1, body } as unknown as Envelope;
    },
  } as unknown as Bridge;
}

it("opens the link the server made", async () => {
  const openUrl = vi.fn(async () => {});
  const bridge = bridgeReplying("admin_link.created", {
    url: "https://admin.example/#admin_link=abc",
    valid_until: "2026-01-01T00:00:00Z",
  });

  expect(await openAdminPanel(bridge, openUrl)).toEqual({ ok: true });
  expect(openUrl).toHaveBeenCalledWith("https://admin.example/#admin_link=abc");
  await openAdminPanel(bridge, openUrl, "features/feedback");
  expect(openUrl).toHaveBeenLastCalledWith(
    "https://admin.example/#admin_link=abc&page=features%2Ffeedback",
  );
});

it("gives an error and opens nothing when it is refused", async () => {
  const openUrl = vi.fn(async () => {});
  const bridge = bridgeReplying("admin.refused", { reason: "service_failed" });

  const result = await openAdminPanel(bridge, openUrl);

  expect(result.ok).toBe(false);
  expect(openUrl).not.toHaveBeenCalled();
});

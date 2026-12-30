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

/** Opens what comes, as the app does. */
function opener() {
  const opened: string[] = [];
  const openUrl = vi.fn(async (url: Promise<string>) => {
    opened.push(await url);
  });
  return { opened, openUrl };
}

it("opens the link the server made", async () => {
  const { opened, openUrl } = opener();
  const bridge = bridgeReplying("admin_link.created", {
    url: "https://admin.example/#admin_link=abc",
    valid_until: "2026-01-01T00:00:00Z",
  });

  const result = openAdminPanel(bridge, openUrl);
  // Within the touch: a browser blocks a tab that opens later.
  expect(openUrl).toHaveBeenCalledOnce();
  expect(await result).toEqual({ ok: true });
  await openAdminPanel(bridge, openUrl, "feedback/r-1");
  expect(opened).toEqual([
    "https://admin.example/#admin_link=abc",
    "https://admin.example/#admin_link=abc&page=feedback%2Fr-1",
  ]);
});

it("opens nothing, without an error, when a call began while the link was made", async () => {
  const { opened, openUrl } = opener();
  const bridge = bridgeReplying("admin_link.created", {
    url: "https://admin.example/#admin_link=abc",
  });
  let isInCall = false;
  const result = openAdminPanel(bridge, openUrl, "feedback/r", () => !isInCall);
  isInCall = true;
  expect(await result).toEqual({ ok: true });
  expect(opened).toEqual([]);
});

it("gives an error and opens nothing when it is refused", async () => {
  const { opened, openUrl } = opener();
  const bridge = bridgeReplying("admin.refused", { reason: "service_failed" });

  expect(await openAdminPanel(bridge, openUrl)).toEqual({
    ok: false,
    error: "The server could not make the admin link.",
  });
  expect(opened).toEqual([]);
});

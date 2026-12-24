// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { useShownAccent } from "./useShownAccent";

afterEach(cleanup);

/** Answers `settings.read` from the accents kept by owner type. */
function fakeBridge(kept: { household?: unknown; person?: unknown }) {
  const asked: string[] = [];
  const listeners = new Map<string, () => void>();
  const bridge = {
    async request(_type: string, body: { owner: { type: "household" } }) {
      asked.push(body.owner.type);
      const value = kept[body.owner.type];
      return {
        type: "settings.values",
        body: { values: value ? [{ setting_key: "accent", value }] : [] },
      };
    },
    on(type: string, listener: () => void) {
      listeners.set(type, listener);
      return () => listeners.delete(type);
    },
  } as unknown as Bridge;
  return { bridge, asked, emit: (type: string) => listeners.get(type)?.() };
}

const root = document.documentElement;

test("the household's accent gives way to the person's own", async () => {
  const kept: { household: unknown; person?: unknown } = {
    household: { accent_name: "ember" },
  };
  const { bridge, emit } = fakeBridge(kept);
  renderHook(() => useShownAccent(bridge, "person-1", false));
  await waitFor(() => expect(root.classList).toContain("accent-ember"));

  kept.person = {
    accent_name: "own",
    accent_own_first_light_colour: "#112233",
    accent_own_first_dark_colour: "#445566",
    accent_own_second_light_colour: "#778899",
    accent_own_second_dark_colour: "#aabbcc",
  };
  emit("settings.written");
  await waitFor(() =>
    expect(root.style.getPropertyValue("--accent")).not.toBe(""),
  );
  expect(root.classList).not.toContain("accent-ember");
});

test("a member never asks for the household's accent", async () => {
  const { bridge, asked } = fakeBridge({});
  renderHook(() => useShownAccent(bridge, "person-1", true));
  await waitFor(() => expect(asked).toEqual(["person"]));
});

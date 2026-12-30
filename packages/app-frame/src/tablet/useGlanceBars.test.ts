// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import { watchGlanceBars } from "./lastGlanceBars";
import { useGlanceBars } from "./useGlanceBars";

const shopping = {
  bar_kind: "list",
  fact: {
    fact_kind: "list",
    list_id: "list-1",
    list_name: "Shopping",
    open_entry_count: 7,
  },
};

test("bars that home sent before the idle screen is there still show", () => {
  const listeners = new Map<string, Set<(body: unknown) => void>>();
  const bridge = {
    send: () => 0,
    request: () => new Promise(() => {}),
    on: (type: string, listener: (body: unknown) => void) => {
      const heard = listeners.get(type) ?? new Set();
      heard.add(listener);
      listeners.set(type, heard);
      return () => heard.delete(listener);
    },
  } as unknown as Bridge;
  watchGlanceBars(bridge);
  for (const listener of listeners.get("glance.bars") ?? []) {
    listener({ bars: [shopping] });
  }
  const { result } = renderHook(() => useGlanceBars(bridge, new Date()));
  expect(result.current).toHaveLength(1);
});

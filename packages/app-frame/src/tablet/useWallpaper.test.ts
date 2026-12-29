// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useWallpaper } from "./useWallpaper";

beforeEach(() => {
  vi.useFakeTimers();
  // The fake bridge puts the picture's id in the media type, so the address
  // names the picture.
  URL.createObjectURL = (blob) => `blob:${(blob as Blob).type}`;
  URL.revokeObjectURL = () => {};
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

/** A bridge with one gallery that changes every minute. */
function fakeBridge(firstOrder: string[]) {
  let order = firstOrder;
  let changed = () => {};
  const bridge = {
    request: async (type: string, body: { picture_id?: string }) =>
      type === "device_copy.wallpaper_read"
        ? {
            body: {
              gallery: {
                gallery_id: "g1",
                change_every_minutes: 1,
                pictures: order.map((id) => ({ picture_id: id })),
              },
            },
          }
        : { body: { picture_base64: "", media_type: body.picture_id } },
    on: (_type: string, listener: () => void) => {
      changed = listener;
      return () => {};
    },
  } as unknown as Bridge;
  const reorder = (next: string[]) => {
    order = next;
    changed();
  };
  return { bridge, reorder };
}

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

test("a new order keeps the picture on show for its time, then shows the next in it", async () => {
  const { bridge, reorder } = fakeBridge(["a", "b", "c"]);
  const { result } = renderHook(() => useWallpaper(bridge));
  await pass(0);
  expect(result.current.url).toBe("blob:a");
  await pass(60_000);
  expect(result.current.url).toBe("blob:b");

  await pass(40_000);
  reorder(["b", "a", "c"]);
  await pass(0);
  expect(result.current.url).toBe("blob:b");
  await pass(19_000);
  expect(result.current.url).toBe("blob:b");
  await pass(1_000);
  expect(result.current.url).toBe("blob:a");

  // The picture on show is removed: the first one shows.
  reorder(["c", "b"]);
  await pass(0);
  expect(result.current.url).toBe("blob:c");
});

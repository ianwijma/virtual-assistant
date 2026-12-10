// @vitest-environment jsdom

import type { Favourite } from "@heem/bridge";
import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import { createFakeSpeechApi } from "./api";
import { useFavourites, voiceFavourite } from "./favourites";

test("a refused star is taken back alone: a star saved in the meantime stays", async () => {
  const api = createFakeSpeechApi();
  const a = voiceFavourite("a");
  const b = voiceFavourite("b");
  let refuseA: (error: Error) => void = () => {};
  // One object for every render: the hook reloads when the api changes.
  const scripted = {
    ...api,
    favourites: async () => [],
    addFavourite: (favourite: Favourite) =>
      favourite === a
        ? new Promise<Favourite[]>((_, reject) => {
            refuseA = reject;
          })
        : Promise.resolve([b]),
  };
  const { result } = renderHook(() => useFavourites(scripted));
  await act(async () => {});
  act(() => result.current.setFavourite(a, true)); // pending
  await act(async () => result.current.setFavourite(b, true)); // succeeds
  expect(result.current.favourites).toEqual([b]);
  await act(async () => refuseA(new Error("refused"))); // then A is refused
  expect(result.current.favourites).toEqual([b]);
  expect(result.current.favouriteProblem).toBe("refused");
});

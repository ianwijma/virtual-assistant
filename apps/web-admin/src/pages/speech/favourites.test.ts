// @vitest-environment jsdom

import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import { createFakeSpeechApi } from "./api";
import { useFavourites, voiceFavourite } from "./favourites";

test("a refused star is taken back alone: a star saved in the meantime stays", async () => {
  const api = createFakeSpeechApi();
  const a = voiceFavourite("a");
  const b = voiceFavourite("b");
  let refuseA: (error: Error) => void = () => {};
  const base = { ...api, favourites: async () => [] };
  const { result } = renderHook(() =>
    useFavourites({
      ...base,
      addFavourite: (favourite) =>
        favourite === a
          ? new Promise((_, reject) => {
              refuseA = reject;
            })
          : Promise.resolve([b]),
    }),
  );
  await act(async () => {});
  act(() => result.current.setFavourite(a, true)); // pending
  await act(async () => result.current.setFavourite(b, true)); // succeeds
  expect(result.current.favourites).toEqual([b]);
  await act(async () => refuseA(new Error("refused"))); // then A is refused
  expect(result.current.favourites).toEqual([b]);
  expect(result.current.favouriteProblem).toBe("refused");
});

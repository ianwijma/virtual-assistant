// The favourites of the voice and model selectors: the helpers that name one,
// and the hook that keeps the person's list for a page.

import type { Favourite } from "@heem/bridge";
import { useCallback, useEffect, useState } from "react";
import type { SpeechApi } from "./api";

export const voiceFavourite = (voiceId: string): Favourite => ({
  type: "voice",
  voice_id: voiceId,
});

export const modelFavourite = (
  providerName: string,
  modelName: string,
): Favourite => ({
  type: "model",
  provider_name: providerName,
  model_name: modelName,
});

export function sameFavourite(one: Favourite, other: Favourite): boolean {
  if (one.type === "voice") {
    return other.type === "voice" && one.voice_id === other.voice_id;
  }
  return (
    other.type === "model" &&
    one.provider_name === other.provider_name &&
    one.model_name === other.model_name
  );
}

/** The person's favourites, and a way to star or unstar one. A failed save leaves the list as it was. */
export function useFavourites(speechApi: SpeechApi) {
  const [favourites, setFavourites] = useState<Favourite[]>([]);
  useEffect(() => {
    let current = true;
    speechApi
      .favourites()
      .then((listed) => {
        if (current) setFavourites(listed);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [speechApi]);
  const setFavourite = useCallback(
    (favourite: Favourite, on: boolean) => {
      (on
        ? speechApi.addFavourite(favourite)
        : speechApi.removeFavourite(favourite)
      )
        .then(setFavourites)
        .catch(() => {});
    },
    [speechApi],
  );
  return { favourites, setFavourite };
}

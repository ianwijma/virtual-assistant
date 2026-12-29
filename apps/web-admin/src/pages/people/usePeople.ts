import { useCallback, useEffect, useRef, useState } from "react";
import type { PeopleApi, PersonEntry } from "./api";

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

/**
 * What the People list and page need: the people, the removed ones, the photo
 * addresses, the chosen person, and a `reload` for after a change.
 */
export function usePeople(
  api: PeopleApi,
  enabled = true,
  /** The person whose page is open at the start, when the list has them. */
  openAtStart?: string,
) {
  const [people, setPeople] = useState<PersonEntry[]>([]);
  const [removed, setRemoved] = useState<PersonEntry[]>([]);
  const [photos, setPhotos] = useState<Record<string, string>>({});
  const [chosen, setChosen] = useState(openAtStart);
  const [problem, setProblem] = useState("");
  // Only the newest request may set the state.
  const latest = useRef(0);
  const known = useRef(new Set<string>());

  const reload = useCallback(() => {
    latest.current += 1;
    const mine = latest.current;
    Promise.all([api.listPeople(), api.listRemoved()]).then(
      ([listed, gone]) => {
        if (mine !== latest.current) return;
        setPeople(listed);
        setRemoved(gone);
        setProblem("");
        setChosen((current) =>
          [...listed, ...gone].some((one) => one.id === current)
            ? current
            : listed[0]?.id,
        );
        // The list does not say who has a photo: ask for each one not asked yet.
        for (const one of [...listed, ...gone]) {
          if (known.current.has(one.id)) continue;
          known.current.add(one.id);
          api.photoUrl(one.id).then(
            (url) => {
              if (url) setPhotos((current) => ({ ...current, [one.id]: url }));
            },
            () => known.current.delete(one.id),
          );
        }
      },
      (error: unknown) => {
        if (mine === latest.current) setProblem(messageOf(error));
      },
    );
  }, [api]);

  // Not enabled (a member): nothing is asked.
  useEffect(() => {
    if (enabled) reload();
    return () => {
      latest.current += 1;
    };
  }, [enabled, reload]);

  /** Fetches one person's photo again, after an upload. */
  const refreshPhoto = useCallback(
    async (person: string) => {
      const url = await api.photoUrl(person);
      if (url) setPhotos((current) => ({ ...current, [person]: url }));
    },
    [api],
  );

  return {
    people,
    removed,
    photos,
    chosen,
    setChosen,
    reload,
    refreshPhoto,
    problem,
  };
}

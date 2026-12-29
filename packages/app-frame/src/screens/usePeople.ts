import type { Bridge, DevicePeople, DevicePersonPhoto } from "@heem/bridge";
import { useEffect, useState } from "react";

export type ScreenPerson = {
  personId: string;
  /** Absent when the person has no name set: no initial is shown. */
  name?: string;
  accent?: unknown;
  /** An address of the photo (an object URL), when the person has one. */
  photoUrl?: string;
};

export function photoUrlOf(body: DevicePersonPhoto): string | undefined {
  if (body.photo_base64 === undefined) return undefined;
  const text = atob(body.photo_base64);
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
  return URL.createObjectURL(
    new Blob([bytes], { type: body.content_type ?? "image/jpeg" }),
  );
}

/**
 * The people the device knows, with their photos, read from the core
 * (`device_copy.people_read`, `device_copy.person_photo_read`). A photo
 * address is an object URL, freed when the hook ends.
 *
 * The list is read again when `readAgain` changes: the screens mount before
 * the device is signed in, and a photo or name may come after the first read.
 */
export function usePeople(bridge: Bridge, readAgain = ""): ScreenPerson[] {
  const [people, setPeople] = useState<ScreenPerson[]>([]);
  useEffect(() => {
    let stopped = false;
    const urls: string[] = [];
    (async () => {
      const answer = await bridge.request("device_copy.people_read", {});
      const body = answer.body as DevicePeople;
      if (stopped) return;
      setPeople(
        body.people.map((person) => ({
          personId: person.person_id,
          name: person.name,
          accent: person.accent,
        })),
      );
      for (const person of body.people) {
        if (!person.has_photo) continue;
        const photo = await bridge.request("device_copy.person_photo_read", {
          person_id: person.person_id,
        });
        const url = photoUrlOf(photo.body as DevicePersonPhoto);
        if (url === undefined) continue;
        if (stopped) {
          URL.revokeObjectURL(url);
          return;
        }
        urls.push(url);
        setPeople((list) =>
          list.map((entry) =>
            entry.personId === person.person_id
              ? { ...entry, photoUrl: url }
              : entry,
          ),
        );
      }
    })().catch((error) => console.warn("people: could not read", error));
    return () => {
      stopped = true;
      for (const url of urls) URL.revokeObjectURL(url);
    };
  }, [bridge, readAgain]);
  return people;
}

import type {
  Bridge,
  DeviceLists,
  DevicePeople,
  DevicePerson,
  DevicePersonPhoto,
  HouseholdList,
} from "@heem/bridge";
import { useEffect, useState } from "react";

/** The lists and the people of the household, from the core's copy. */
export type ListsCopy = {
  lists: HouseholdList[];
  people: DevicePerson[];
  /** Photo addresses by person id. */
  photos: Record<string, string>;
  /** The first read of the lists has come back. */
  loaded: boolean;
};

function bodyOf<T>(envelope: { body: unknown }): T {
  return envelope.body as T;
}

/**
 * Reads the lists and the people from the core's local copy, and reads the
 * lists again whenever the core says they changed.
 */
export function useListsCopy(bridge: Bridge): ListsCopy {
  const [lists, setLists] = useState<HouseholdList[]>([]);
  const [people, setPeople] = useState<DevicePerson[]>([]);
  const [photos, setPhotos] = useState<Record<string, string>>({});
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    let live = true;
    const read = () => {
      bridge
        .request("device_copy.lists_read", {})
        .then((envelope) => {
          if (live && envelope.type === "device_copy.lists") {
            setLists(bodyOf<DeviceLists>(envelope).lists);
            setLoaded(true);
          }
        })
        .catch(() => {});
    };
    read();
    const stop = bridge.on("device_copy.lists_changed", read);
    return () => {
      live = false;
      stop();
    };
  }, [bridge]);

  useEffect(() => {
    let live = true;
    bridge
      .request("device_copy.people_read", {})
      .then((envelope) => {
        if (!live || envelope.type !== "device_copy.people") return;
        const read = bodyOf<DevicePeople>(envelope).people;
        setPeople(read);
        for (const person of read.filter((entry) => entry.has_photo)) {
          bridge
            .request("device_copy.person_photo_read", {
              person_id: person.person_id,
            })
            .then((reply) => {
              if (!live || reply.type !== "device_copy.person_photo") return;
              const photo = bodyOf<DevicePersonPhoto>(reply);
              if (!photo.photo_base64) return;
              const address = `data:${photo.content_type ?? "image/jpeg"};base64,${photo.photo_base64}`;
              setPhotos((held) => ({ ...held, [person.person_id]: address }));
            })
            .catch(() => {});
        }
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [bridge]);

  return { lists, people, photos, loaded };
}

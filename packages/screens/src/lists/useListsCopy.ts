import type {
  Bridge,
  DeviceLists,
  DevicePeople,
  DevicePerson,
  DevicePersonPhoto,
  EndedListShare,
  HouseholdList,
} from "@heem/bridge";
import { useEffect, useState } from "react";
import { sharedCopy } from "../cards/sharedCopy";

/** The lists and the people of the household, from the core's copy. */
export type ListsCopy = {
  lists: HouseholdList[];
  people: DevicePerson[];
  /** Photo addresses by person id. */
  photos: Record<string, string>;
  /** The lists that others stopped sharing, which were not told yet. */
  endedShares: EndedListShare[];
  /** The first read of the lists has come back. */
  loaded: boolean;
};

function bodyOf<T>(envelope: { body: unknown }): T {
  return envelope.body as T;
}

const nothingRead: ListsCopy = {
  lists: [],
  people: [],
  photos: {},
  endedShares: [],
  loaded: false,
};

type Update = (change: (copy: ListsCopy) => ListsCopy) => void;

/**
 * Reads the lists from the core's local copy, and again whenever the core says
 * they changed. Gives back how to stop.
 */
function watchLists(bridge: Bridge, update: Update): () => void {
  let live = true;
  const read = () => {
    bridge
      .request("device_copy.lists_read", {})
      .then((envelope) => {
        if (live && envelope.type === "device_copy.lists") {
          const body = bodyOf<DeviceLists>(envelope);
          const { lists, ended_shares: endedShares = [] } = body;
          update((copy) => ({ ...copy, lists, endedShares, loaded: true }));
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
}

/** The same for the people of the household and their photos. */
function watchPeople(bridge: Bridge, update: Update): () => void {
  let live = true;
  const read = () => {
    bridge
      .request("device_copy.people_read", {})
      .then((envelope) => {
        if (!live || envelope.type !== "device_copy.people") return;
        const { people } = bodyOf<DevicePeople>(envelope);
        update((copy) => ({ ...copy, people }));
        for (const person of people.filter((entry) => entry.has_photo)) {
          bridge
            .request("device_copy.person_photo_read", {
              person_id: person.person_id,
            })
            .then((reply) => {
              if (!live || reply.type !== "device_copy.person_photo") return;
              const photo = bodyOf<DevicePersonPhoto>(reply);
              if (!photo.photo_base64) return;
              const address = `data:${photo.content_type ?? "image/jpeg"};base64,${photo.photo_base64}`;
              update((copy) => ({
                ...copy,
                photos: { ...copy.photos, [person.person_id]: address },
              }));
            })
            .catch(() => {});
        }
      })
      .catch(() => {});
  };
  read();
  const stop = bridge.on("device_copy.people_changed", read);
  return () => {
    live = false;
    stop();
  };
}

/**
 * The lists and the people, read for this screen. The people are read again when
 * `peopleFor` changes, such as when a sheet that names them opens: what changed
 * while home was out of reach is not told.
 */
export function useListsCopy(bridge: Bridge, peopleFor?: string): ListsCopy {
  const [copy, setCopy] = useState(nothingRead);
  useEffect(() => watchLists(bridge, setCopy), [bridge]);
  useEffect(() => watchPeople(bridge, setCopy), [bridge, peopleFor]);
  return copy;
}

/** The same, read once for all the cards that show it. */
export const useSharedListsCopy = sharedCopy(
  () => nothingRead,
  (bridge, update: Update) => {
    const stops = [watchLists(bridge, update), watchPeople(bridge, update)];
    return () => {
      for (const stop of stops) stop();
    };
  },
);

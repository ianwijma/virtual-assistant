import type { Bridge } from "@heem/bridge";
import { useState, useSyncExternalStore } from "react";

/**
 * One reading of a copy for all the cards on a bridge. It starts with the first
 * card that shows it and ends with the last.
 */
export function sharedCopy<State>(
  /** What is shown before the first read, made again for each new reading. */
  initial: () => State,
  /** Read the copy and keep reading. Gives back how to stop. */
  watch: (
    bridge: Bridge,
    update: (change: (state: State) => State) => void,
  ) => () => void,
) {
  const stores = new WeakMap<Bridge, ReturnType<typeof storeFor>>();
  function storeFor(bridge: Bridge) {
    let state = initial();
    let stop: (() => void) | undefined;
    const readers = new Set<() => void>();
    return {
      get: () => state,
      subscribe: (reader: () => void) => {
        readers.add(reader);
        stop ??= watch(bridge, (change) => {
          state = change(state);
          for (const each of readers) each();
        });
        return () => {
          readers.delete(reader);
          if (readers.size > 0) return;
          stop?.();
          stop = undefined;
          state = initial();
        };
      },
    };
  }
  return function useSharedCopy(bridge: Bridge): State {
    const [store] = useState(() => {
      const known = stores.get(bridge) ?? storeFor(bridge);
      stores.set(bridge, known);
      return known;
    });
    return useSyncExternalStore(store.subscribe, store.get);
  };
}

// The Web Locks of one browser, as far as the tab's place uses them. jsdom has
// none. Only the tests use this.

interface Held {
  name: string;
  clientId: string;
  stolen: () => void;
}

interface Waiting {
  name: string;
  grant: () => void;
}

export function fakeLocks() {
  const held = new Map<string, Held>();
  const queue: Waiting[] = [];
  const paused = new Set<string>();
  const aborted = () => new DOMException("the lock is gone", "AbortError");

  const next = (name: string) => {
    if (held.has(name)) return;
    const index = queue.findIndex((waiting) => waiting.name === name);
    if (index >= 0) queue.splice(index, 1)[0]?.grant();
  };

  /** `navigator.locks` of one tab. */
  const tab = (clientId: string) => {
    const request = (
      name: string,
      ...rest: [LockOptions | LockGrantedCallback<unknown>, unknown?]
    ) => {
      const options = typeof rest[0] === "function" ? {} : rest[0];
      const callback = (
        typeof rest[0] === "function" ? rest[0] : rest[1]
      ) as LockGrantedCallback<unknown>;
      return new Promise((resolve, reject) => {
        const grant = () => {
          const lock: Held = {
            name,
            clientId,
            // A paused tab does not hear of it.
            stolen: () => {
              if (!paused.has(clientId)) reject(aborted());
            },
          };
          held.set(name, lock);
          queueMicrotask(async () => {
            const result = await callback({ name, mode: "exclusive" });
            if (held.get(name) !== lock) return;
            held.delete(name);
            resolve(result);
            next(name);
          });
        };
        if (options.steal) {
          held.get(name)?.stolen();
          held.delete(name);
          grant();
          return;
        }
        const waiting = { name, grant };
        options.signal?.addEventListener("abort", () => {
          const index = queue.indexOf(waiting);
          if (index < 0) return;
          queue.splice(index, 1);
          reject(aborted());
        });
        queue.push(waiting);
        next(name);
      });
    };
    const query = async () => ({
      held: [...held.values()].map(({ name, clientId }) => ({
        name,
        clientId,
      })),
    });
    return { request, query } as unknown as LockManager;
  };

  return {
    tab,
    pause: (clientId: string) => paused.add(clientId),
    holder: (name: string) => held.get(name)?.clientId,
  };
}

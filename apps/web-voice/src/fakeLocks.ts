// The Web Locks of one browser, as far as the tab's place uses them. jsdom has
// none. Only the tests use this.

interface Held {
  name: string;
  clientId: string;
  ended: () => void;
}

interface Waiting {
  name: string;
  grant: () => void;
}

export function fakeLocks() {
  const held = new Map<string, Held>();
  const queue: Waiting[] = [];
  const paused = new Set<string>();
  let nextGrantDelay = 0;
  const aborted = () => new DOMException("the lock is gone", "AbortError");

  const next = (name: string) => {
    if (held.has(name)) return;
    const index = queue.findIndex((waiting) => waiting.name === name);
    if (index >= 0) queue.splice(index, 1)[0]?.grant();
  };
  /** Its holder did not let go: it hears `AbortError`. */
  const end = (name: string) => {
    held.get(name)?.ended();
    held.delete(name);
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
        let hasRun = false;
        const grant = () => {
          const lock: Held = {
            name,
            clientId,
            // A paused tab does not hear of it.
            ended: () => {
              if (!paused.has(clientId)) reject(aborted());
            },
          };
          held.set(name, lock);
          const release = () => {
            if (held.get(name) !== lock) return false;
            held.delete(name);
            next(name);
            return true;
          };
          // As the standard says: the callback comes later, also when the lock
          // was stolen meanwhile, but not when the signal aborted. The lock is
          // held until then.
          const run = async () => {
            hasRun = true;
            if (options.signal?.aborted) {
              release();
              return;
            }
            const result = await callback({ name, mode: "exclusive" });
            if (release()) resolve(result);
          };
          if (nextGrantDelay) setTimeout(run, nextGrantDelay);
          else queueMicrotask(run);
          nextGrantDelay = 0;
        };
        if (options.steal) {
          end(name);
          grant();
          return;
        }
        const waiting = { name, grant };
        // The request fails at once, also one that is granted and whose callback
        // has not run yet.
        options.signal?.addEventListener("abort", () => {
          if (hasRun) return;
          const index = queue.indexOf(waiting);
          if (index >= 0) queue.splice(index, 1);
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
    /** The browser takes a lock away, as WebKit does from a suspended page. */
    letGo(name: string) {
      end(name);
      next(name);
    },
    /** The callback of the next grant comes this much later. */
    delayNextGrant(ms: number) {
      nextGrantDelay = ms;
    },
  };
}

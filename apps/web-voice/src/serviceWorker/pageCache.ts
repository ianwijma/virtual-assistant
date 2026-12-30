// The page of one build, whole in a cache of its own. Only files on the list of
// the build ever go in, each with its hash checked, so nothing of a person does
// and two versions never mix.
import { PAGE_CACHE_PREFIX } from "./keptPageMessages";
import { isOlderVersion } from "./versionOrder";

/** `hash`: as in the `integrity` of a fetch. */
export type KeptFile = { path: string; hash: string };

export type PageBuild = {
  version: string;
  /** Another one for each other version or list of files. */
  buildId: string;
  files: KeptFile[];
};

const FETCHES_AT_ONCE = 6;

/** Goes in last, with the version: a cache without it was never whole. */
const RECORD_PATH = "kept-page-record";
type PageRecord = { version: string };

async function hashOf(response: Response) {
  const digest = await crypto.subtle.digest(
    "SHA-256",
    await response.arrayBuffer(),
  );
  return `sha256-${btoa(String.fromCharCode(...new Uint8Array(digest)))}`;
}

/** Safari plays a sound only when it gets the part that it asked for. */
async function partOf(request: Request, whole: Response): Promise<Response> {
  const asked = /^bytes=(\d+)-(\d*)$/.exec(request.headers.get("range") ?? "");
  if (!asked) return whole;
  const body = await whole.blob();
  const start = Number(asked[1]);
  const end = Math.min(
    asked[2] ? Number(asked[2]) : body.size - 1,
    body.size - 1,
  );
  if (start > end) {
    return new Response(null, {
      status: 416,
      headers: { "content-range": `bytes */${body.size}` },
    });
  }
  return new Response(body.slice(start, end + 1), {
    status: 206,
    headers: {
      "content-type": whole.headers.get("content-type") ?? "",
      "content-range": `bytes ${start}-${end}/${body.size}`,
    },
  });
}

export function createPageCache(
  build: PageBuild,
  scope: string,
  browser: { caches: CacheStorage; fetch: typeof fetch },
) {
  const { caches } = browser;
  const cacheName = `${PAGE_CACHE_PREFIX}${build.buildId}`;
  const addressOf = (path: string) => new URL(path, scope).href;
  const hashes = new Map(build.files.map(({ path, hash }) => [path, hash]));
  let repairing: Promise<void> | undefined;

  /** `open` would make an empty one. */
  const openExisting = async (name: string) =>
    (await caches.has(name)) ? caches.open(name) : undefined;

  const recordOf = async (name: string) => {
    const cache = await openExisting(name);
    const record = await cache?.match(addressOf(RECORD_PATH));
    return (await record?.json()) as PageRecord | undefined;
  };

  const otherCaches = async () =>
    (await caches.keys()).filter(
      (name) => name.startsWith(PAGE_CACHE_PREFIX) && name !== cacheName,
    );

  const missingFiles = async (cache: Cache) => {
    const kept = new Set((await cache.keys()).map(({ url }) => url));
    return build.files.filter(({ path }) => !kept.has(addressOf(path)));
  };

  const isWhole = async () => {
    const cache = await openExisting(cacheName);
    if (!cache || !(await recordOf(cacheName))) return false;
    return (await missingFiles(cache)).length === 0;
  };

  /** The first that fails stops the others, and none runs on after this. */
  const fetchInto = async (cache: Cache, files: KeptFile[]) => {
    const rest = [...files];
    const stop = new AbortController();
    const lane = async () => {
      for (let file = rest.shift(); file; file = rest.shift()) {
        const address = addressOf(file.path);
        const response = await browser.fetch(address, {
          cache: "no-store",
          redirect: "error",
          integrity: file.hash,
          signal: stop.signal,
        });
        if (!response.ok) throw new Error(`${file.path}: ${response.status}`);
        await cache.put(address, response);
      }
    };
    const lanes = Array.from({ length: FETCHES_AT_ONCE }, () =>
      lane().catch((error: unknown) => {
        rest.length = 0;
        stop.abort();
        throw error;
      }),
    );
    const ends = await Promise.allSettled(lanes);
    const failed = ends.find((end) => end.status === "rejected");
    if (failed) throw failed.reason;
  };

  /**
   * Keep the whole page, or nothing of it. What is there already was checked, so
   * only what is missing is fetched.
   */
  const store = async () => {
    try {
      const cache = await caches.open(cacheName);
      await fetchInto(cache, await missingFiles(cache));
      const record: PageRecord = { version: build.version };
      await cache.put(addressOf(RECORD_PATH), Response.json(record));
      if (!(await isWhole())) throw new Error("the browser did not keep it");
    } catch (error) {
      // One that was whole may be in use, and works but for what is missing.
      if (!(await recordOf(cacheName))) await caches.delete(cacheName);
      throw error;
    }
  };

  /** Fetches what went missing, if home still has this build. */
  const repair = () => {
    repairing ??= (async () => {
      if (!(await isWhole())) await store();
    })().finally(() => {
      repairing = undefined;
    });
    return repairing;
  };

  /** What home gave for a file that is missing here. */
  const learnFrom = async (response: Response, path: string) => {
    const isGone = response.status === 404 || response.status === 410;
    // A redirect, a part or a fault says nothing about the file.
    if (!isGone && response.status !== 200) return;
    if (isGone || (await hashOf(response)) !== hashes.get(path)) {
      // Home has another build, and this one cannot be made whole any more: the
      // next page comes from home.
      await caches.delete(cacheName);
    } else await repair();
  };

  return {
    isListed: (path: string) => hashes.has(path),
    isWhole,
    store,
    repair,

    /** Whether another cache has the whole page of a newer version. */
    async keepsNewer() {
      for (const name of await otherCaches()) {
        const record = await recordOf(name);
        if (record && isOlderVersion(build.version, record.version)) {
          return true;
        }
      }
      return false;
    },

    async deleteOthers() {
      for (const name of await otherCaches()) await caches.delete(name);
    },

    /**
     * The kept file, or else what home has. `later` gets work that goes on after
     * the answer.
     */
    async answer(
      request: Request,
      path: string,
      later: (work: Promise<unknown>) => void,
    ): Promise<Response> {
      try {
        const cache = await openExisting(cacheName);
        const kept = await cache?.match(addressOf(path), { ignoreVary: true });
        if (kept) return await partOf(request, kept);
      } catch {
        // The browser cannot read it: home can still answer.
      }
      const response = await browser.fetch(request);
      later(learnFrom(response.clone(), path).catch(() => {}));
      return response;
    },
  };
}

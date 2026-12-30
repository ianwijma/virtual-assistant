// The page of one build, whole in a cache of its own. Only files on the list of
// the build ever go in, each with its hash checked, so nothing of a person does
// and two versions never mix.
import { INDEX_FILE } from "./keptAddresses";
import { ACTIVE_PAGE_CACHE, PAGE_CACHE_PREFIX } from "./keptPageMessages";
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
/** For one file. The largest is 6 MB. */
const FETCH_WAIT_MS = 60_000;

/** Goes in last, with the version: a cache without it was never whole. */
const RECORD_PATH = "kept-page-record";
type PageRecord = { version: string };

/** In `ACTIVE_PAGE_CACHE`: the build whose worker took over last. */
const ACTIVE_PATH = "active-page-note";
type ActiveNote = Pick<PageBuild, "version" | "buildId">;

/** The tab that asks for a file, and the one that opens with it. */
export type AskingTab = { clientId: string; resultingClientId: string };

/** `Response.json` is not in every browser that Heem opens in. */
const jsonOf = (value: PageRecord | ActiveNote) =>
  new Response(JSON.stringify(value));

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
        const timer = setTimeout(() => stop.abort(), FETCH_WAIT_MS);
        try {
          const response = await browser.fetch(address, {
            cache: "no-store",
            redirect: "error",
            integrity: file.hash,
            signal: stop.signal,
          });
          if (!response.ok) throw new Error(`${file.path}: ${response.status}`);
          await cache.put(address, response);
        } finally {
          clearTimeout(timer);
        }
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
      await cache.put(addressOf(RECORD_PATH), jsonOf(record));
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

  /** Read to its end first: an answer that breaks off cannot be taken back. */
  const readKept = async (path: string) => {
    try {
      const cache = await openExisting(cacheName);
      const kept = await cache?.match(addressOf(path), { ignoreVary: true });
      if (!kept) return "missing";
      const { status, headers } = kept;
      return new Response(await kept.arrayBuffer(), { status, headers });
    } catch {
      return "unreadable";
    }
  };

  /** One that is unreadable stays until home gave it, and is not missing. */
  const replace = async (path: string, response: Response) => {
    const cache = await openExisting(cacheName);
    await cache?.put(addressOf(path), response);
  };

  /** Whether home's file is the one of this build. A fault does not say so. */
  const judge = async (response: Response, path: string) => {
    if (response.status === 404 || response.status === 410) return "other";
    if (response.status !== 200) return "unknown";
    const isSame = (await hashOf(response.clone())) === hashes.get(path);
    return isSame ? "same" : "other";
  };

  /**
   * The tabs that have the page of this build. The browser may stop the worker,
   * which then forgets them.
   */
  const ownTabs = new Set<string>();

  return {
    isListed: (path: string) => hashes.has(path),
    isWhole,
    store,
    repair,

    /** Only the page in use counts: one that never took over keeps nobody out. */
    async isOlderThanActive() {
      const cache = await openExisting(ACTIVE_PAGE_CACHE);
      const note = await cache?.match(addressOf(ACTIVE_PATH));
      if (!note) return false;
      const { version, buildId } = (await note.json()) as ActiveNote;
      return (
        isOlderVersion(build.version, version) &&
        // A page that was dropped keeps nobody out either.
        Boolean(await recordOf(`${PAGE_CACHE_PREFIX}${buildId}`))
      );
    },

    async noteActive() {
      const { version, buildId } = build;
      const note: ActiveNote = { version, buildId };
      const cache = await caches.open(ACTIVE_PAGE_CACHE);
      await cache.put(addressOf(ACTIVE_PATH), jsonOf(note));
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
      asking: AskingTab,
      later: (work: Promise<unknown>) => void,
    ): Promise<Response> {
      const isIndex = path === INDEX_FILE;
      const isOwn = () => {
        if (isIndex && asking.resultingClientId) {
          ownTabs.add(asking.resultingClientId);
        }
      };
      const kept = await readKept(path);
      if (kept instanceof Response) {
        isOwn();
        return partOf(request, kept);
      }
      if (!isIndex && !ownTabs.has(asking.clientId)) {
        const record = await recordOf(cacheName).catch(() => undefined);
        // No page is kept here, so this tab has home's, and gets home's files.
        if (!record) return browser.fetch(request);
      }
      // Whole, so that it can be checked. A page may be sent on elsewhere.
      const response = await (isIndex
        ? browser.fetch(request)
        : browser.fetch(addressOf(path), { cache: "no-store" }));
      const found = await judge(response, path);
      if (found === "unknown") return response;
      if (found === "same") {
        isOwn();
        const replaced =
          kept === "unreadable"
            ? replace(path, response.clone())
            : Promise.resolve();
        later(replaced.then(repair).catch(() => {}));
        return partOf(request, response);
      }
      // Home has another build, and this one cannot be made whole any more. From
      // now on each page comes from home, with all its files.
      try {
        await caches.delete(cacheName);
      } catch {
        // The browser cannot: home's answer is good all the same.
      }
      return isIndex ? response : Response.error();
    },
  };
}

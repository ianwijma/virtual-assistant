import { createHash } from "node:crypto";
import { expect, test } from "vitest";
import { keptPathOf } from "./keptAddresses";
import { createPageCache, type PageBuild } from "./pageCache";
import { isOlderVersion } from "./versionOrder";

const SCOPE = "https://home.example/app/";

test("a version is older by its numbers, and a candidate than its release", () => {
  const inOrder = [
    "0.0.1-rc.9",
    "0.0.1-rc.10",
    "0.0.1",
    "0.0.2-rc.1",
    "0.0.10",
    "0.1.0",
    "1.0.0",
  ];
  for (const [at, version] of inOrder.entries()) {
    for (const [otherAt, other] of inOrder.entries()) {
      expect(isOlderVersion(version, other), `${version} ${other}`).toBe(
        at < otherAt,
      );
    }
  }
  expect(isOlderVersion("development", "1.0.0")).toBe(false);
  expect(isOlderVersion("1.0.0", "development")).toBe(false);
});

test.each([
  ["/app/", "index.html"],
  ["/app/?notification=n1", "index.html"],
  ["/app/lists", "index.html"],
  ["/app/lists/shopping", "index.html"],
  ["/app/index.html", "index.html"],
  ["/app/assets/a.js", "assets/a.js"],
  // The browser goes to the network by itself.
  ["/app/assets/b.js", undefined],
  ["/app/assets", undefined],
  ["/app/assets/lists", undefined],
  ["/app/version.json", undefined],
  ["/app/service-worker.js", undefined],
  ["/app/measure-figure.html", undefined],
  ["/app", undefined],
  ["/", undefined],
  ["/lists", undefined],
  ["/connection", undefined],
  ["/ca.crt", undefined],
  ["https://other.example/app/", undefined],
])("%s is answered with %s", (address, path) => {
  const listed = ["index.html", "assets/a.js"];
  expect(
    keptPathOf(new URL(address, SCOPE).href, SCOPE, (one) =>
      listed.includes(one),
    ),
  ).toBe(path);
});

/** The caches of one browser, as far as the page cache uses them. */
function fakeCaches() {
  const all = new Map<string, Map<string, Response>>();
  const cacheOf = (kept: Map<string, Response>) => ({
    keys: async () => [...kept.keys()].map((url) => ({ url })),
    match: async (address: string) => kept.get(address)?.clone(),
    put: async (address: string, response: Response) => {
      kept.set(address, response);
    },
    delete: async (address: string) => kept.delete(address),
  });
  const caches = {
    has: async (name: string) => all.has(name),
    keys: async () => [...all.keys()],
    delete: async (name: string) => all.delete(name),
    open: async (name: string) => {
      const kept = all.get(name) ?? new Map<string, Response>();
      all.set(name, kept);
      return cacheOf(kept);
    },
  } as unknown as CacheStorage;
  return { all, caches };
}

type Files = Record<string, string>;

const integrityOf = (text: string) =>
  `sha256-${createHash("sha256").update(text).digest("base64")}`;

const buildOf = (version: string, files: Files): PageBuild => ({
  version,
  buildId: version,
  files: Object.entries(files).map(([path, text]) => ({
    path,
    hash: integrityOf(text),
  })),
});

/** A home that serves these files, or is off. It checks as a browser does. */
function fakeHome(files: Files) {
  const home = { files, isOff: false };
  const get = async (asked: string | Request, options: RequestInit = {}) => {
    if (home.isOff) throw new TypeError("no network");
    const { pathname } = new URL(typeof asked === "string" ? asked : asked.url);
    const text = home.files[pathname.replace("/app/", "")];
    const isOther = options.integrity !== integrityOf(text ?? "");
    if (options.integrity && isOther) throw new TypeError("another hash");
    return new Response(text ?? "", { status: text === undefined ? 404 : 200 });
  };
  return { home, get: get as typeof fetch };
}

const first = { "index.html": "page 1", "assets/a.js": "code 1" };
const second = { "index.html": "page 2", "assets/b.js": "code 2" };

/** The answer for this file in this tab, once the worker is done after it. */
async function ask(
  page: ReturnType<typeof createPageCache>,
  path: string,
  tab = "tab",
) {
  const work: Promise<unknown>[] = [];
  const request = new Request(new URL(path, SCOPE));
  const asking =
    path === "index.html"
      ? { clientId: "", resultingClientId: tab }
      : { clientId: tab, resultingClientId: "" };
  const response = await page.answer(request, path, asking, (one) =>
    work.push(one),
  );
  await Promise.all(work);
  return response.type === "error" ? "network error" : response.text();
}

test("a page is kept whole and works without home, or not at all", async () => {
  const { all, caches } = fakeCaches();
  const { home, get } = fakeHome(first);
  const page = createPageCache(buildOf("1.0.0", first), SCOPE, {
    caches,
    fetch: get,
  });
  // The server was swapped in the middle.
  home.files = { ...first, "assets/a.js": "code 2" };
  await expect(page.store()).rejects.toThrow();
  expect(all.size).toBe(0);
  expect(await page.isWhole()).toBe(false);

  home.files = first;
  await page.store();
  home.isOff = true;
  expect(await page.isWhole()).toBe(true);
  expect(await ask(page, "index.html")).toBe("page 1");
  const part = await page.answer(
    new Request(`${SCOPE}assets/a.js`, { headers: { range: "bytes=2-3" } }),
    "assets/a.js",
    { clientId: "tab", resultingClientId: "" },
    () => {},
  );
  expect(part.status).toBe(206);
  expect(part.headers.get("content-range")).toBe("bytes 2-3/6");
  expect(await part.text()).toBe("de");
});

test("only a newer page that is in use keeps an older one out", async () => {
  const { all, caches } = fakeCaches();
  const newer = createPageCache(buildOf("1.0.1", second), SCOPE, {
    caches,
    fetch: fakeHome(second).get,
  });
  const older = createPageCache(buildOf("1.0.1-rc.2", first), SCOPE, {
    caches,
    fetch: fakeHome(first).get,
  });
  await older.store();
  await older.noteActive();
  // It is stored, and only waits.
  await newer.store();
  expect(await older.isOlderThanActive()).toBe(false);
  expect(await newer.isOlderThanActive()).toBe(false);
  await newer.noteActive();
  expect(await older.isOlderThanActive()).toBe(true);

  await caches.open("of the admin panel");
  await newer.deleteOthers();
  expect([...all.keys()].sort()).toEqual([
    "heem.web-app.active-page",
    "heem.web-app.page.1.0.1",
    "of the admin panel",
  ]);
  // One that was dropped keeps nobody out.
  await caches.delete("heem.web-app.page.1.0.1");
  expect(await older.isOlderThanActive()).toBe(false);
});

test("what went missing comes from home, and the page is whole again", async () => {
  const { all, caches } = fakeCaches();
  const { home, get } = fakeHome(first);
  const page = createPageCache(buildOf("1.0.0", first), SCOPE, {
    caches,
    fetch: get,
  });
  await page.store();
  const [kept] = all.values();
  kept?.delete(`${SCOPE}assets/a.js`);
  // Without home the rest of it stays.
  home.isOff = true;
  await expect(ask(page, "assets/a.js")).rejects.toThrow("no network");
  await expect(page.repair()).rejects.toThrow("no network");
  expect(await ask(page, "index.html")).toBe("page 1");
  home.isOff = false;
  expect(await ask(page, "assets/a.js")).toBe("code 1");
  expect(await page.isWhole()).toBe(true);

  // One whose body cannot be read is as good as missing.
  const unreadable = new ReadableStream({
    start: (controller) => controller.error(new Error("unreadable")),
  });
  const broken = new Response(unreadable);
  broken.clone = () => broken;
  kept?.set(`${SCOPE}assets/a.js`, broken);
  // It stays until home gave another.
  home.isOff = true;
  await expect(ask(page, "assets/a.js")).rejects.toThrow("no network");
  expect(kept?.get(`${SCOPE}assets/a.js`)).toBe(broken);
  home.isOff = false;
  expect(await ask(page, "assets/a.js")).toBe("code 1");
  home.isOff = true;
  expect(await ask(page, "assets/a.js")).toBe("code 1");
  home.isOff = false;

  // The browser deleted the whole cache, and the worker stayed.
  all.clear();
  expect(await ask(page, "index.html")).toBe("page 1");
  expect(await page.isWhole()).toBe(true);
});

test("home's page is given also when the browser cannot drop the old one", async () => {
  const { all, caches } = fakeCaches();
  const { home, get } = fakeHome(first);
  const page = createPageCache(buildOf("1.0.0", first), SCOPE, {
    caches,
    fetch: get,
  });
  await page.store();
  const [kept] = all.values();
  kept?.delete(`${SCOPE}index.html`);
  home.files = second;
  caches.delete = async () => {
    throw new Error("the storage is broken");
  };
  expect(await ask(page, "index.html")).toBe("page 2");
});

test("a page that home cannot make whole any more is dropped", async () => {
  const { all, caches } = fakeCaches();
  const { home, get } = fakeHome(first);
  const page = createPageCache(buildOf("1.0.0", first), SCOPE, {
    caches,
    fetch: get,
  });
  await page.store();
  expect(await ask(page, "index.html", "old tab")).toBe("page 1");
  const [kept] = all.values();
  kept?.delete(`${SCOPE}assets/a.js`);
  // The same name with other words, as the script of the core has.
  home.files = { ...second, "assets/a.js": "code 2" };
  expect(await ask(page, "assets/a.js", "old tab")).toBe("network error");
  expect(all.size).toBe(0);
  expect(await ask(page, "assets/a.js", "old tab")).toBe("network error");
  // From now on each page comes from home with its files, and is not kept.
  expect(await ask(page, "index.html", "new tab")).toBe("page 2");
  expect(await ask(page, "assets/a.js", "new tab")).toBe("code 2");
  expect(all.size).toBe(0);
});

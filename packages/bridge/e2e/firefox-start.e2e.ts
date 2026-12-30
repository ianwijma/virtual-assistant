// Only to measure, never merged: where the time goes while the web app starts, and
// what changes when one thing about its worker is different.
import { cp, readFile, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import { startTestServer } from "../../../apps/web-admin/src/pages/member/e2e/testServer";
import {
  area,
  heading,
  setUpAsPersonal,
  webAppAddress,
} from "../../../apps/web-admin/src/pages/member/e2e/webAppSteps";
import { inBrowser, openTab, profilePath, test } from "./browser";
import { setUpHome } from "./home";
import { SERVER_PORT } from "./page-address";
import { HOUSEHOLD_HOST } from "./talking";

const WEB_APP = join(import.meta.dirname, "../../../apps/web-voice");

/** Runs in the worker before everything else, and tells the page what happens. */
const PRELUDE = `
{
  const now = () => Math.round(performance.timeOrigin + performance.now());
  const tell = (what) => postMessage({ traced: { at: now(), what } });
  tell("worker runs");
  const streaming = WebAssembly.instantiateStreaming;
  WebAssembly.instantiateStreaming = async (...asked) => {
    const made = await (globalThis.asBytes
      ? WebAssembly.instantiate(await (await asked[0]).arrayBuffer(), asked[1])
      : streaming.apply(WebAssembly, asked));
    tell("wasm is ready");
    return made;
  };
  const open = IDBFactory.prototype.open;
  IDBFactory.prototype.open = function (...asked) {
    const request = open.apply(this, asked);
    tell("storage opens");
    request.addEventListener("success", () => tell("storage is open"));
    return request;
  };
  const begin = IDBDatabase.prototype.transaction;
  const running = new WeakMap();
  IDBDatabase.prototype.transaction = function (...asked) {
    const start = performance.now();
    const transaction = begin.apply(this, asked);
    const kept = { requests: 0, inCalls: performance.now() - start };
    running.set(transaction, kept);
    const end = (how) => () =>
      tell(
        how + " " + asked[1] + ": " + Math.round(performance.now() - start) +
        " ms, requests " + kept.requests + ", in calls " + Math.round(kept.inCalls) + " ms",
      );
    transaction.addEventListener("complete", end("stored"));
    transaction.addEventListener("abort", end("undone"));
    return transaction;
  };
  for (const name of ["put", "add", "get", "getAll", "getAllKeys", "delete", "clear", "count"]) {
    const real = IDBObjectStore.prototype[name];
    IDBObjectStore.prototype[name] = function (...asked) {
      const start = performance.now();
      try {
        return real.apply(this, asked);
      } finally {
        const kept = running.get(this.transaction);
        if (kept) {
          kept.requests += 1;
          kept.inCalls += performance.now() - start;
        }
      }
    };
  }
  const realFetch = globalThis.fetch;
  globalThis.fetch = async (...asked) => {
    const address = String(asked[0]?.url ?? asked[0]).slice(0, 60);
    tell("fetch " + address);
    const answer = await realFetch(...asked);
    tell("answer " + address);
    return answer;
  };
  const RealSocket = WebSocket;
  globalThis.WebSocket = class extends RealSocket {
    constructor(...asked) {
      super(...asked);
      tell("socket new");
      this.addEventListener("open", () => tell("socket open"));
      this.addEventListener("close", () => tell("socket closed"));
    }
  };
  let last = now();
  setInterval(() => {
    if (now() - last > 150) tell("busy for " + (now() - last) + " ms");
    last = now();
  }, 10);
}
`;

type Variant = {
  name: string;
  /** The wasm as a file with a short address, in place of a \`data:\` one. */
  isFile?: boolean;
  /** The data: address stays, but the wasm is made from its bytes. */
  isFromBytes?: boolean;
  prefs?: Record<string, string | boolean>;
};
const VARIANTS: Variant[] = [
  { name: "as it is" },
  { name: "wasm as a file", isFile: true },
  { name: "wasm from bytes", isFromBytes: true },
  {
    name: "as it is, no async stacks",
    prefs: { "javascript.options.asyncstack": false },
  },
];

async function makeVariant(folder: string, { isFile, isFromBytes }: Variant) {
  await cp(join(WEB_APP, "dist"), folder, { recursive: true });
  // Without the kept page: that is one thing less.
  await rm(join(folder, "service-worker.js"));
  const file = join(folder, "heem-bridge-worker.js");
  let script = await readFile(file, "utf8");
  const [, encoded] =
    /data:application\/wasm;base64,([A-Za-z0-9+/=]+)/.exec(script) ?? [];
  if (!encoded) throw new Error("the worker has no wasm inside");
  if (isFile) {
    await writeFile(join(folder, "core.wasm"), Buffer.from(encoded, "base64"));
    script = script.replace(
      `data:application/wasm;base64,${encoded}`,
      "/app/core.wasm",
    );
  }
  const asBytes = isFromBytes ? "globalThis.asBytes = true;" : "";
  await writeFile(file, asBytes + PRELUDE + script);
}

type Traced = { at: number; what: string };

const traceWorker = (tab: Page) =>
  tab.addInitScript(() => {
    const traced: { at: number; what: string }[] = [];
    Object.assign(window, { traced });
    const now = () => Math.round(performance.timeOrigin + performance.now());
    const typeOf = (text: unknown) =>
      typeof text === "string" ? JSON.parse(text).type : undefined;
    window.Worker = class extends Worker {
      constructor(...asked: ConstructorParameters<typeof Worker>) {
        super(...asked);
        traced.push({ at: now(), what: "worker new" });
        this.addEventListener("message", ({ data }) => {
          if (data?.traced) traced.push(data.traced);
          const type = typeOf(data);
          if (type) traced.push({ at: now(), what: `<- ${type}` });
        });
      }
      override postMessage(message: unknown, options?: unknown) {
        const type = typeOf(message);
        if (type) traced.push({ at: now(), what: `-> ${type}` });
        super.postMessage(message, options as Transferable[]);
      }
    };
  });

/** What was traced since this page was loaded, in ms since then. */
async function tell(tab: Page, name: string) {
  const { origin, traced } = await tab.evaluate(() => ({
    origin: performance.timeOrigin,
    traced: (window as unknown as { traced: Traced[] }).traced,
  }));
  const lines = traced
    .sort((a, b) => a.at - b.at)
    .map(({ at, what }) => `${Math.round(at - origin)} ${what}`);
  console.log(`[trace] ${name}\n[trace]   ${lines.join("\n[trace]   ")}`);
}

test("where the start of the web app goes", async ({ browserType }) => {
  test.setTimeout(900_000);
  const server = await startTestServer({ httpsPort: SERVER_PORT });
  const address = webAppAddress(server).replace("heem.invalid", HOUSEHOLD_HOST);
  const inWebApp = (variant: Variant, work: (tab: Page) => Promise<void>) =>
    inBrowser(
      browserType,
      async (context) => {
        const tab = await context.newPage();
        await traceWorker(tab);
        await work(tab);
      },
      `${variant.name} ${Date.now()}`,
      /./,
      [`--host-resolver-rules=MAP ${HOUSEHOLD_HOST} 127.0.0.1`],
      {
        "network.dns.localDomains": HOUSEHOLD_HOST,
        ...variant.prefs,
      } as Record<string, string>,
    );
  try {
    const folders = new Map<Variant, string>();
    for (const variant of VARIANTS) {
      const folder = profilePath(`page ${variant.name}`);
      await makeVariant(folder, variant);
      folders.set(variant, folder);
    }
    const serve = async (variant: Variant) => {
      await server.stopForNow();
      await server.startAgain({ webAppDir: folders.get(variant) });
    };

    // At localhost, before the set-up of home: no name is looked up here.
    for (const variant of VARIANTS.slice(0, 2)) {
      await serve(variant);
      await inWebApp(variant, async (tab) => {
        await tab.goto(`${server.origin}/app/`);
        await expect(heading(tab, "Finish setting up Heem")).toBeVisible({
          timeout: 60_000,
        });
        await tell(tab, `localhost, ${variant.name}`);
      });
    }

    await inBrowser(
      browserType,
      async (context) => setUpHome(await openTab(context), server),
      "set-up",
    );
    for (const variant of VARIANTS) {
      await serve(variant);
      await inWebApp(variant, async (tab) => {
        await tab.goto(address);
        await expect(heading(tab, "Hello")).toBeVisible({ timeout: 60_000 });
        await setUpAsPersonal(tab, server, "Laptop");
        await tell(tab, `household, ${variant.name}, first opening and set-up`);
        await tab.reload();
        await expect(area(tab, "Overview")).toBeVisible({ timeout: 60_000 });
        await tab.waitForTimeout(3000);
        await tell(tab, `household, ${variant.name}, opened again`);
      });
    }
  } finally {
    await server.stop();
  }
});

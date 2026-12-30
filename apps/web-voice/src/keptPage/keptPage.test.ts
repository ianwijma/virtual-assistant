import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  keptPageQuestionOf,
  TAKE_OVER,
} from "../serviceWorker/keptPageMessages";
import {
  createKeptPage,
  type KeepingBrowser,
  LOAD_WAIT_MS,
  TRIES_LIMIT,
} from "./keptPage";

beforeEach(() => void vi.useFakeTimers({ toFake: ["setTimeout"] }));
afterEach(() => void vi.useRealTimers());

/** A worker that says what it keeps, and takes over when it is told to. */
class FakeWorker extends EventTarget {
  state: ServiceWorkerState = "installing";
  isWhole = true;
  repairs = 0;
  /** Home did not give what is missing. */
  endRepair: () => unknown = () => {};
  onTakeOver = () => {};
  constructor(
    readonly version: string,
    readonly buildId = version,
  ) {
    super();
  }
  become(state: ServiceWorkerState) {
    this.state = state;
    this.dispatchEvent(new Event("statechange"));
  }
  postMessage(message: { type: string }, [port]: MessagePort[] = []) {
    if (message.type === TAKE_OVER) this.onTakeOver();
    const { version, buildId, isWhole } = this;
    const tell = () => port?.postMessage({ version, buildId, isWhole });
    tell();
    if (!keptPageQuestionOf(message)?.mayRepair || isWhole) return;
    this.repairs++;
    this.endRepair = tell;
  }
}

class FakeRegistration extends EventTarget {
  installing: FakeWorker | null = null;
  waiting: FakeWorker | null = null;
  active: FakeWorker | null = null;
  /** What the server has when it is asked. */
  onUpdate = async () => {};
  update = vi.fn(() => this.onUpdate());
  unregister = vi.fn(async () => true);

  comesIn(worker: FakeWorker) {
    this.installing = worker;
    this.dispatchEvent(new Event("updatefound"));
  }
  isStored() {
    const worker = this.installing;
    this.installing = null;
    this.waiting = worker;
    worker?.become("installed");
  }
  fails() {
    const worker = this.installing;
    this.installing = null;
    worker?.become("redundant");
  }
  runs() {
    const worker = this.waiting;
    this.waiting = null;
    this.active = worker;
    worker?.become("activated");
  }
}

function fakeBrowser() {
  const registration = new FakeRegistration();
  const names = [
    "heem.web-app.page.1",
    "heem.web-app.active-page",
    "of the admin panel",
  ];
  const workers = Object.assign(new EventTarget(), {
    controller: null as FakeWorker | null,
    /** The browser has it from an earlier page. */
    isThere: false,
    getRegistration: async () => (workers.isThere ? registration : undefined),
    register: vi.fn(async () => registration),
  });
  const caches = {
    keys: async () => [...names],
    delete: async (name: string) => names.splice(names.indexOf(name), 1),
  };
  /** `version`: what home says. Off without one. */
  const home = { version: undefined as string | undefined, isSentOn: false };
  const get = async (path: string) => {
    if (path.endsWith("version.json")) {
      if (!home.version) throw new TypeError("no network");
      return Response.json({ server_version: home.version });
    }
    if (home.isSentOn) return { type: "opaqueredirect" };
    throw new TypeError("no network");
  };
  return {
    registration,
    names,
    workers,
    home,
    /** The worker that runs answers for this tab from now on. */
    claim() {
      workers.controller = registration.active;
      workers.dispatchEvent(new Event("controllerchange"));
    },
    browser: { workers, caches, fetch: get } as unknown as KeepingBrowser,
  };
}

/** A page that is open on a worker that keeps version 1, which home runs too. */
async function openKept({ hasController = true } = {}) {
  const fake = fakeBrowser();
  const running = new FakeWorker("1.0.0");
  running.state = "activated";
  fake.registration.active = running;
  fake.workers.isThere = true;
  fake.home.version = "1.0.0";
  if (hasController) fake.workers.controller = running;
  const reload = vi.fn();
  const page = createKeptPage(fake.browser, reload);
  page.start();
  await vi.waitFor(() => expect(page.get().isWhole).toBe(true));
  /** One that takes over when it is told to. */
  const newWorker = (version: string) => {
    const worker = new FakeWorker(version);
    worker.onTakeOver = () => {
      fake.registration.runs();
      fake.claim();
    };
    return worker;
  };
  /** It is stored, and waits. */
  const waits = (version: string) => {
    fake.registration.comesIn(newWorker(version));
    fake.registration.isStored();
  };
  return { ...fake, running, page, reload, newWorker, waits };
}

test("a page is kept only once it may be, and loads nothing anew for that", async () => {
  const { browser, registration, workers, claim } = fakeBrowser();
  const reload = vi.fn();
  const page = createKeptPage(browser, reload);
  page.start();
  const running = vi.fn();
  void page.whenRunning().then(running);
  await page.lookForNewer();
  expect(workers.register).not.toHaveBeenCalled();
  page.keep();
  page.keep();
  await vi.waitFor(() => expect(workers.register).toHaveBeenCalledOnce());
  registration.comesIn(new FakeWorker("1.0.0"));
  expect(page.get()).toEqual({ isWhole: false });
  registration.isStored();
  expect(running).not.toHaveBeenCalled();
  registration.runs();
  claim();
  await vi.waitFor(() => expect(page.get().isWhole).toBe(true));
  expect(page.get().newerVersion).toBeUndefined();
  expect(running).toHaveBeenCalledWith(registration);
  expect(reload).not.toHaveBeenCalled();
});

test("a newer page is told, and a tab loads anew for it", async () => {
  // As one that was loaded past the worker, which loads anew too.
  const { page, registration, home, claim, reload, newWorker } = await openKept(
    { hasController: false },
  );
  home.version = "1.0.1";
  registration.onUpdate = async () => registration.comesIn(newWorker("1.0.1"));
  await page.lookForNewer();
  expect(page.get().newerVersion).toBeUndefined();
  registration.isStored();
  await vi.waitFor(() => expect(page.get().newerVersion).toBe("1.0.1"));
  expect(reload).not.toHaveBeenCalled();
  // Another tab asked for it.
  registration.runs();
  claim();
  expect(reload).toHaveBeenCalledOnce();
});

test("the newest page takes over and is loaded once", async () => {
  const { page, registration, home, reload, newWorker, names } =
    await openKept();
  home.version = "1.0.1";
  registration.onUpdate = async () => {
    registration.comesIn(newWorker("1.0.1"));
    setTimeout(() => registration.isStored(), 1000);
  };
  const loading = page.loadNewest();
  await vi.advanceTimersByTimeAsync(999);
  expect(reload).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  await loading;
  expect(registration.active?.version).toBe("1.0.1");
  expect(reload).toHaveBeenCalledOnce();
  expect(names).toHaveLength(3);
});

test("a newer page does not take over or load when it may not any more, and stays offered", async () => {
  const { page, registration, running, home, reload, waits } = await openKept();
  const isOffered = () => expect(page.get().newerVersion).toBe("1.0.1");
  home.version = "1.0.1";
  await page.lookForNewer();
  waits("1.0.1");
  await vi.waitFor(isOffered);
  // A call started while it came in: the files of this page stay.
  await page.loadNewest({ mayLoad: () => false });
  isOffered();
  expect(registration.active).toBe(running);
  expect(reload).not.toHaveBeenCalled();
  // One that starts after the take-over: the files are gone, so it loads anew.
  await page.loadNewest({ mayLoad: () => registration.active === running });
  expect(registration.active).not.toBe(running);
  expect(reload).toHaveBeenCalledOnce();
  // The browser asked about words of that moment, and the person stayed.
  await page.lookForNewer();
  isOffered();
  await page.loadNewest({ mayLoad: () => true });
  expect(reload).toHaveBeenCalledTimes(2);
});

test("a page that only waited does not take over on an older home", async () => {
  const { page, registration, home, reload, waits, running } = await openKept();
  home.version = "2.0.0";
  await page.lookForNewer();
  waits("2.0.0");
  await vi.waitFor(() => expect(page.get().newerVersion).toBe("2.0.0"));

  // A step back. The browser finds nothing new.
  home.version = "1.0.0";
  await page.lookForNewer();
  expect(page.get().newerVersion).toBeUndefined();
  await page.loadNewest();
  expect(registration.active).toBe(running);
  expect(registration.unregister).not.toHaveBeenCalled();
  expect(reload).toHaveBeenCalledOnce();

  // Or it takes the page in use for another one than the one that waits.
  waits("1.0.0");
  await page.lookForNewer();
  expect(page.get().newerVersion).toBeUndefined();
});

test("a newer page that cannot be stored is tried a few times, and then comes from home", async () => {
  const { page, registration, home, names, reload, newWorker } =
    await openKept();
  home.version = "1.0.1";
  registration.onUpdate = async () => {
    registration.comesIn(newWorker("1.0.1"));
    setTimeout(() => registration.fails(), 0);
  };
  const welcomes = async (count: number) => {
    for (let at = 0; at < count; at++) {
      await page.lookForNewer();
      await vi.advanceTimersByTimeAsync(0);
    }
  };
  await welcomes(TRIES_LIMIT + 2);
  expect(registration.update).toHaveBeenCalledTimes(TRIES_LIMIT);
  // Another version may fit.
  home.version = "1.0.2";
  await welcomes(1);
  expect(registration.update).toHaveBeenCalledTimes(TRIES_LIMIT + 1);

  const loading = page.loadNewest();
  await vi.advanceTimersByTimeAsync(0);
  await loading;
  expect(registration.unregister).toHaveBeenCalledOnce();
  expect(names).toEqual(["of the admin panel"]);
  expect(reload).toHaveBeenCalledOnce();
});

test("the kept page stays when home went away or is only older", async () => {
  const { page, registration, home, reload, newWorker } = await openKept();
  // Home goes away while the page comes in.
  registration.onUpdate = async () => {
    registration.comesIn(newWorker("1.0.1"));
    setTimeout(() => {
      home.version = undefined;
      registration.fails();
    }, 0);
  };
  let loading = page.loadNewest({ isBroken: true });
  await vi.advanceTimersByTimeAsync(0);
  await loading;

  // An older one is refused.
  registration.onUpdate = async () => {
    registration.comesIn(newWorker("0.9.0"));
    setTimeout(() => registration.fails(), 0);
  };
  home.version = "0.9.0";
  loading = page.loadNewest();
  await vi.advanceTimersByTimeAsync(0);
  await loading;
  expect(reload).toHaveBeenCalledTimes(2);
  expect(registration.unregister).not.toHaveBeenCalled();

  // But a page that does not work gives way to it.
  loading = page.loadNewest({ isBroken: true });
  await vi.advanceTimersByTimeAsync(0);
  await loading;
  expect(registration.unregister).toHaveBeenCalledOnce();
  expect(reload).toHaveBeenCalledTimes(3);
});

test("it never takes longer than its limit", async () => {
  const { page, registration, home, reload, newWorker } = await openKept();
  home.version = "1.0.1";
  registration.onUpdate = async () => registration.comesIn(newWorker("1.0.1"));
  void page.loadNewest();
  await vi.advanceTimersByTimeAsync(LOAD_WAIT_MS - 1);
  expect(reload).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(reload).toHaveBeenCalledOnce();
  // What comes in later waits for the next time.
  registration.isStored();
  await vi.advanceTimersByTimeAsync(LOAD_WAIT_MS);
  expect(registration.waiting?.version).toBe("1.0.1");
});

test("a page at an address that home sends on is forgotten, and not without home", async () => {
  const { page, registration, home } = await openKept();
  registration.onUpdate = () => Promise.reject(new TypeError("no script"));
  await page.lookForNewer();
  expect(registration.unregister).not.toHaveBeenCalled();
  home.isSentOn = true;
  await page.lookForNewer();
  expect(registration.unregister).toHaveBeenCalledOnce();
});

test("what is missing is fetched a few times in the life of a page", async () => {
  const { page, running, home, registration } = await openKept();
  running.isWhole = false;
  /** Until the answers on the message ports have come. */
  const answered = () => new Promise((resolve) => setImmediate(resolve));
  for (let at = 0; at < TRIES_LIMIT + 2; at++) {
    // The second question during one repair is no try of its own.
    for (let asked = 0; asked < 2; asked++) {
      await page.lookForNewer();
      await vi.waitFor(() => expect(page.get().isWhole).toBe(false));
      await answered();
    }
    expect(running.repairs).toBe(Math.min(at + 1, TRIES_LIMIT));
    running.endRepair();
    await answered();
    await answered();
  }
  // Nothing is asked of a home that does not answer.
  registration.update.mockClear();
  home.version = undefined;
  await page.lookForNewer();
  expect(registration.update).not.toHaveBeenCalled();
});

test("a page that is forgotten is not kept again", async () => {
  const { page, registration, names, workers } = await openKept();
  await page.forget();
  expect(page.get()).toEqual({ isWhole: false, newerVersion: undefined });
  expect(names).toEqual(["of the admin panel"]);
  page.keep();
  await page.lookForNewer();
  expect(registration.update).not.toHaveBeenCalled();
  expect(workers.register).not.toHaveBeenCalled();
});

test("a browser that cannot keep a page only loads anew", async () => {
  const reload = vi.fn();
  // The same as no browser: tests run as the dev server does.
  const none = createKeptPage(undefined, reload);
  none.start();
  none.keep();
  await none.lookForNewer();
  await none.forget();
  await none.loadNewest();
  expect(reload).toHaveBeenCalledOnce();
  await expect(none.whenRunning()).rejects.toThrow();

  const { browser, workers } = fakeBrowser();
  workers.register.mockRejectedValue(new DOMException("", "SecurityError"));
  const untrusted = createKeptPage(browser, reload);
  untrusted.start();
  untrusted.keep();
  await untrusted.lookForNewer();
  await untrusted.loadNewest({ isBroken: true });
  expect(reload).toHaveBeenCalledTimes(2);
  expect(untrusted.get()).toEqual({ isWhole: false });
  await expect(untrusted.whenRunning()).rejects.toThrow();
});

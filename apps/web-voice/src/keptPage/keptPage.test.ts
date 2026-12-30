import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TAKE_OVER } from "../serviceWorker/keptPageMessages";
import { createKeptPage, FIND_WAIT_MS, type KeepingBrowser } from "./keptPage";

beforeEach(() => void vi.useFakeTimers({ toFake: ["setTimeout"] }));
afterEach(() => void vi.useRealTimers());

/** A worker that says what it keeps, and takes over when it is told to. */
class FakeWorker extends EventTarget {
  state: ServiceWorkerState = "installing";
  constructor(
    readonly version: string,
    readonly onTakeOver: () => void = () => {},
  ) {
    super();
  }
  become(state: ServiceWorkerState) {
    this.state = state;
    this.dispatchEvent(new Event("statechange"));
  }
  postMessage({ type }: { type: string }, [port]: MessagePort[] = []) {
    if (type === TAKE_OVER) this.onTakeOver();
    port?.postMessage({ version: this.version, isWhole: true });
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
  runs() {
    const worker = this.waiting;
    this.waiting = null;
    this.active = worker;
    worker?.become("activated");
  }
}

function fakeBrowser() {
  const registration = new FakeRegistration();
  const names = ["heem.web-app.page.1", "of the admin panel"];
  const workers = Object.assign(new EventTarget(), {
    controller: null as FakeWorker | null,
    register: vi.fn(async () => registration),
  });
  const caches = {
    keys: async () => [...names],
    delete: async (name: string) => names.splice(names.indexOf(name), 1),
  };
  return {
    registration,
    names,
    workers,
    /** The worker that runs answers for this tab from now on. */
    claim() {
      workers.controller = registration.active;
      workers.dispatchEvent(new Event("controllerchange"));
    },
    browser: { workers, caches } as unknown as KeepingBrowser,
  };
}

/** A page that is open on a worker that keeps version 1. */
async function openKept() {
  const fake = fakeBrowser();
  const running = new FakeWorker("1.0.0");
  running.state = "activated";
  fake.registration.active = running;
  fake.workers.controller = running;
  const reload = vi.fn();
  const page = createKeptPage(fake.browser, reload);
  page.start();
  await vi.waitFor(() => expect(page.get().isWhole).toBe(true));
  return { ...fake, page, reload };
}

test("the first worker keeps the page that is open, and loads nothing anew", async () => {
  const { browser, registration, workers, claim } = fakeBrowser();
  const reload = vi.fn();
  const page = createKeptPage(browser, reload);
  page.start();
  page.start();
  const running = vi.fn();
  void page.whenRunning().then(running);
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

test("a newer page is told once it is stored, and each tab loads anew for it", async () => {
  const { page, registration, claim, reload } = await openKept();
  const told = vi.fn();
  page.subscribe(told);
  registration.onUpdate = async () =>
    registration.comesIn(new FakeWorker("1.0.1"));
  await page.lookForNewer();
  expect(page.get().newerVersion).toBeUndefined();
  registration.isStored();
  await vi.waitFor(() => expect(page.get().newerVersion).toBe("1.0.1"));
  expect(told).toHaveBeenCalledOnce();
  expect(reload).not.toHaveBeenCalled();
  // Another tab asked for it.
  registration.runs();
  claim();
  expect(reload).toHaveBeenCalledOnce();
});

test("the newest page takes over and is loaded once", async () => {
  const { page, registration, claim, reload } = await openKept();
  registration.onUpdate = async () => {
    registration.comesIn(
      new FakeWorker("1.0.1", () => {
        registration.runs();
        claim();
      }),
    );
    setTimeout(() => registration.isStored(), 1000);
  };
  const loading = page.loadNewest();
  await vi.advanceTimersByTimeAsync(999);
  expect(reload).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  await loading;
  expect(registration.active?.version).toBe("1.0.1");
  expect(reload).toHaveBeenCalledOnce();
});

test("a newer page is still offered to who stays, and then only loads anew", async () => {
  const { page, registration, claim, reload } = await openKept();
  const isOffered = () => expect(page.get().newerVersion).toBe("1.0.1");
  registration.comesIn(
    new FakeWorker("1.0.1", () => {
      registration.runs();
      claim();
    }),
  );
  registration.isStored();
  await vi.waitFor(isOffered);
  // The browser asks about words that are not saved, so the page stays.
  await page.loadNewest();
  isOffered();
  expect(reload).toHaveBeenCalledTimes(1);
  await page.loadNewest();
  isOffered();
  expect(reload).toHaveBeenCalledTimes(2);
});

test("the page is loaded anew without a newer one, and when home stays silent", async () => {
  const { page, registration, reload } = await openKept();
  registration.onUpdate = async () => {
    // The page of an older server: its worker refuses.
    const older = new FakeWorker("0.9.0");
    registration.comesIn(older);
    registration.installing = null;
    older.become("redundant");
  };
  await page.loadNewest();
  expect(reload).toHaveBeenCalledTimes(1);

  registration.onUpdate = () => Promise.reject(new TypeError("no network"));
  await page.lookForNewer();
  await page.loadNewest();
  expect(reload).toHaveBeenCalledTimes(2);

  registration.onUpdate = () => new Promise(() => {});
  const loading = page.loadNewest();
  await vi.advanceTimersByTimeAsync(FIND_WAIT_MS);
  await loading;
  expect(reload).toHaveBeenCalledTimes(3);
});

test("a first worker that failed is tried again at the next welcome", async () => {
  const { browser, workers } = fakeBrowser();
  const page = createKeptPage(browser, vi.fn());
  page.start();
  await page.lookForNewer();
  expect(workers.register).toHaveBeenCalledTimes(2);
});

test("a page that is forgotten is not kept again", async () => {
  const { page, registration, names, workers } = await openKept();
  await page.forget();
  expect(page.get()).toEqual({ isWhole: false, newerVersion: undefined });
  expect(registration.unregister).toHaveBeenCalledOnce();
  expect(names).toEqual(["of the admin panel"]);
  await page.lookForNewer();
  expect(registration.update).not.toHaveBeenCalled();
  expect(workers.register).toHaveBeenCalledOnce();
});

test("a browser that cannot keep a page only loads anew", async () => {
  const reload = vi.fn();
  // The same as no browser: tests run as the dev server does.
  const none = createKeptPage(undefined, reload);
  none.start();
  await none.lookForNewer();
  await none.forget();
  await none.loadNewest();
  expect(reload).toHaveBeenCalledOnce();
  await expect(none.whenRunning()).rejects.toThrow();

  const { browser, workers } = fakeBrowser();
  workers.register.mockRejectedValue(new DOMException("", "SecurityError"));
  const untrusted = createKeptPage(browser, reload);
  untrusted.start();
  await untrusted.lookForNewer();
  await untrusted.loadNewest();
  expect(reload).toHaveBeenCalledTimes(2);
  expect(untrusted.get()).toEqual({ isWhole: false });
  await expect(untrusted.whenRunning()).rejects.toThrow();
});

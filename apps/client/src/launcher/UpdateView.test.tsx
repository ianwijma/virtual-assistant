// @vitest-environment jsdom

import { fakeAppUpdateApi, fakeOffer } from "@heem/app-frame/settings";
import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { beforeAll, expect, test } from "vitest";
import { LauncherView } from "./LauncherView";
import { updateButtonWords, updateEnterWords } from "./UpdateView";

beforeAll(() => {
  // React's `act` asks for this outside a testing library.
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  // jsdom has none of these; the components ask for them.
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  Element.prototype.scrollIntoView = () => {};
});

const bridge = {
  send: () => 1,
  request: async () => ({ type: "none", id: 1, body: {} }),
  on: () => () => {},
  subscribe: () => () => {},
} as unknown as Bridge;

async function open(api: ReturnType<typeof fakeAppUpdateApi>) {
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  await act(async () =>
    root.render(
      <ReducedMotionProvider reduced>
        <LauncherView
          bridge={bridge}
          usage={{ scores: async () => new Map(), used: async () => {} }}
          active
          assistantName="Juno"
          personName="Ada"
          appUpdateApi={api}
          onOpenAssistant={() => {}}
          onOpenSettings={() => {}}
          onClose={() => {}}
        />
      </ReducedMotionProvider>,
    ),
  );
  const button = (words: string) =>
    [...page.querySelectorAll("button")].find(
      (one) => one.textContent === words,
    );
  return { page, root, button };
}

test("the bar leads to the update screen, which upgrades and cancels", async () => {
  const api = fakeAppUpdateApi({ offered: fakeOffer });
  const { page, root, button } = await open(api);
  await act(async () => button("See what is new")?.click());
  expect(page.textContent).toContain(fakeOffer.releases[1]?.changes[0]);
  await act(async () => button("Upgrade")?.click());
  expect(page.textContent).toContain("Downloading, 0 of 23 MB");
  await act(async () => button("Cancel")?.click());
  expect(button("Upgrade")).toBeTruthy();
  await act(async () => api.change({ offered: null }));
  expect(page.textContent).toContain("Heem is up to date.");
  await act(async () => root.unmount());
});

test("while the home server is older, only the button itself upgrades", async () => {
  const status = await fakeAppUpdateApi({ offered: fakeOffer }).read();
  expect(updateButtonWords(status, "0.0.1-rc.6")).toBe("Upgrade anyway");
  expect(updateEnterWords(status, "0.0.1-rc.6")).toBeUndefined();
  for (const server of ["0.0.1-rc.7", "0.0.1", undefined])
    expect(updateEnterWords(status, server)).toBe("Upgrade");
});

test("a status that comes late does not bring an older state back", async () => {
  const api = fakeAppUpdateApi({ offered: fakeOffer });
  const { root, button } = await open(api);
  await act(async () => button("See what is new")?.click());
  await act(async () => button("Upgrade")?.click());
  const late = await api.read();
  await act(async () => button("Cancel")?.click());
  await act(async () => api.change(late));
  expect(button("Cancel")).toBeUndefined();
  expect(button("Upgrade")).toBeTruthy();
  await act(async () => root.unmount());
});

test("an app that does not update itself shows nothing of it", async () => {
  const api = fakeAppUpdateApi({ supported: false, offered: fakeOffer });
  const { page, root } = await open(api);
  expect(page.textContent).not.toContain("is ready");
  await act(async () => root.unmount());
});

// @vitest-environment jsdom

import { afterEach, expect, test, vi } from "vitest";
import { openPage } from "./openPage";

afterEach(() => vi.restoreAllMocks());

const ADDRESS = "https://heem.example/#admin_link=abc";

/** The browser gives this tab, with what it copied from this one. */
function givesTab() {
  const tab = {
    opener: window as Window | null,
    sessionStorage: { clear: vi.fn() },
    location: { replace: vi.fn() },
    close: vi.fn(),
  };
  const open = vi
    .spyOn(window, "open")
    .mockReturnValue(tab as unknown as Window);
  return { tab, open };
}

test("a tab opens at the touch, and gets the address and nothing of this tab", async () => {
  const { tab, open } = givesTab();
  let come: (address: string) => void = () => {};
  const opened = openPage(new Promise<string>((resolve) => (come = resolve)));
  expect(open).toHaveBeenCalledWith("", "_blank");
  expect(tab.opener).toBeNull();
  expect(tab.sessionStorage.clear).toHaveBeenCalledOnce();
  expect(tab.location.replace).not.toHaveBeenCalled();
  come(ADDRESS);
  await opened;
  expect(tab.location.replace).toHaveBeenCalledWith(ADDRESS);
  expect(tab.close).not.toHaveBeenCalled();
});

test("the tab closes when no address comes, and the caller hears why", async () => {
  const { tab } = givesTab();
  const refused = new Error("refused");
  await expect(openPage(Promise.reject(refused))).rejects.toBe(refused);
  expect(tab.close).toHaveBeenCalledOnce();
  expect(tab.location.replace).not.toHaveBeenCalled();
});

test("without a tab the page changes in this one", async () => {
  vi.spyOn(window, "open").mockReturnValue(null);
  const assign = vi.fn();
  vi.stubGlobal("location", { assign });
  try {
    await openPage(Promise.resolve(ADDRESS));
    expect(assign).toHaveBeenCalledWith(ADDRESS);
  } finally {
    vi.unstubAllGlobals();
  }
});

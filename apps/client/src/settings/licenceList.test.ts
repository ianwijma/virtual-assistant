import { afterEach, describe, expect, it, vi } from "vitest";
import { loadLicenceList } from "./licenceList";

describe("loadLicenceList", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("uses the fixture outside a production build, never a generated file", async () => {
    // A generated public/licences.json may exist; it must not be fetched.
    const fetchSpy = vi.fn();
    vi.stubGlobal("fetch", fetchSpy);
    const list = await loadLicenceList();
    expect(list.licence_entries.length).toBeGreaterThan(0);
    expect(fetchSpy).not.toHaveBeenCalled();
  });
});

import { describe, expect, it } from "vitest";
import { loadLicenceList } from "./licenceList";

describe("loadLicenceList", () => {
  it("falls back to the fixture outside a production build", async () => {
    const list = await loadLicenceList();
    expect(list.licence_entries.length).toBeGreaterThan(0);
  });
});

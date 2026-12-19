import { describe, expect, it, vi } from "vitest";
import { applicationActions } from "./applications";
import { orderActions } from "./order";

const applications = [
  { desktop_file_id: "heem-proof.desktop", application_name: "Heem Proof App" },
  { desktop_file_id: "other.desktop", application_name: "Other Tool" },
];

describe("applicationActions", () => {
  it("finds an application by name and starts it by its desktop file ID", () => {
    const launch = vi.fn();
    const found = orderActions(
      applicationActions(applications, launch),
      new Map(),
      "proof",
    );
    expect(found.map((action) => action.title)).toEqual(["Heem Proof App"]);
    found[0]?.run({} as never);
    expect(launch).toHaveBeenCalledWith("heem-proof.desktop");
  });
});

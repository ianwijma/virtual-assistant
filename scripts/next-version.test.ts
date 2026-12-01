import { describe, expect, it } from "vitest";
import { nextVersion, workspaceVersion } from "./next-version";

describe("nextVersion", () => {
  it("makes the first candidate from a stable version", () => {
    expect(nextVersion("1.2.3", "patch")).toBe("1.2.4-rc.0");
    expect(nextVersion("1.2.3", "minor")).toBe("1.3.0-rc.0");
    expect(nextVersion("1.2.3", "major")).toBe("2.0.0-rc.0");
  });

  it("makes the next candidate of the same target", () => {
    expect(nextVersion("1.3.0-rc.0", "minor")).toBe("1.3.0-rc.1");
    expect(nextVersion("0.0.1-rc.9", "patch")).toBe("0.0.1-rc.10");
  });

  it("starts again for a different target", () => {
    expect(nextVersion("1.3.0-rc.1", "major")).toBe("2.0.0-rc.0");
  });

  it("rejects invalid input", () => {
    expect(() => nextVersion("1.2", "patch")).toThrow();
    expect(() => nextVersion("1.2.3-beta.1", "patch")).toThrow();
    expect(() => nextVersion("1.2.3", "huge")).toThrow();
  });
});

describe("workspaceVersion", () => {
  it("reads the version under [workspace.package]", () => {
    const toml =
      '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.4.1"\n\n[workspace.dependencies]\nx = "1.0.0"\n';
    expect(workspaceVersion(toml)).toBe("0.4.1");
  });
});

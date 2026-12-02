import { describe, expect, it } from "vitest";
import { nextVersion, workspaceVersion } from "./next-version";

describe("nextVersion", () => {
  it("makes the first candidate from a stable version", () => {
    expect(nextVersion("1.2.3", "patch", "prerelease")).toBe("1.2.4-rc.0");
    expect(nextVersion("1.2.3", "minor", "prerelease")).toBe("1.3.0-rc.0");
    expect(nextVersion("1.2.3", "major", "prerelease")).toBe("2.0.0-rc.0");
  });

  it("makes the next candidate of the same target", () => {
    expect(nextVersion("1.3.0-rc.0", "minor", "prerelease")).toBe("1.3.0-rc.1");
    expect(nextVersion("0.0.1-rc.9", "patch", "prerelease")).toBe(
      "0.0.1-rc.10",
    );
  });

  it("starts again for a different target", () => {
    expect(nextVersion("1.3.0-rc.1", "major", "prerelease")).toBe("2.0.0-rc.0");
  });

  it("makes a stable version from a stable version", () => {
    expect(nextVersion("1.2.3", "patch", "release")).toBe("1.2.4");
    expect(nextVersion("1.2.3", "minor", "release")).toBe("1.3.0");
    expect(nextVersion("1.2.3", "major", "release")).toBe("2.0.0");
  });

  it("makes a stable version from a candidate", () => {
    expect(nextVersion("1.3.0-rc.1", "minor", "release")).toBe("1.3.0");
    expect(nextVersion("1.3.0-rc.1", "major", "release")).toBe("2.0.0");
  });

  it("rejects invalid input", () => {
    expect(() => nextVersion("1.2", "patch", "prerelease")).toThrow();
    expect(() => nextVersion("1.2.3-beta.1", "patch", "prerelease")).toThrow();
    expect(() => nextVersion("1.2.3", "huge", "prerelease")).toThrow();
    expect(() => nextVersion("1.2.3", "patch", "final")).toThrow();
    expect(() => nextVersion("1.2.3", "patch", "")).toThrow();
  });
});

describe("workspaceVersion", () => {
  it("reads the version under [workspace.package]", () => {
    const toml =
      '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.4.1"\n\n[workspace.dependencies]\nx = "1.0.0"\n';
    expect(workspaceVersion(toml)).toBe("0.4.1");
  });
});

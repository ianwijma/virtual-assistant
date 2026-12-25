import { describe, expect, it } from "vitest";
import { releaseNotes, safeSubject } from "./release-notes";

const release = {
  tag: "v1.3.0",
  previousTag: "v1.2.0",
  subjects: ["Fix (#1)"],
  repository: "owner/repo",
  image: "ghcr.io/owner/image",
};

describe("safeSubject", () => {
  it("neutralises mentions and HTML outside code spans", () => {
    expect(safeSubject("Bump @types/node <b> `@heem/ui <x>` (#2)")).toBe(
      "Bump @<!-- -->types/node &lt;b> `@heem/ui <x>` (#2)",
    );
  });
});

describe("releaseNotes", () => {
  it("links the comparison and names the image", () => {
    const notes = releaseNotes(release);
    expect(notes).toContain("/owner/repo/compare/v1.2.0...v1.3.0");
    expect(notes).toContain("`ghcr.io/owner/image:1.3.0`");
  });

  it("cuts a list that is too long for GitHub", () => {
    const subjects = Array.from({ length: 2000 }, () => "x".repeat(100));
    const notes = releaseNotes({ ...release, subjects });
    expect(notes.length).toBeLessThanOrEqual(125_000);
    expect(notes).toMatch(/- and \d+ more\n\n<\/details>\n$/);
  });
});

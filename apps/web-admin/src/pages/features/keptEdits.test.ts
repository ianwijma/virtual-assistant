import { expect, test } from "vitest";
import type { FeedbackReports, WallpaperGalleries } from "./features";
import { keptFeedbackEdits } from "./feedbackEdits";
import { keptWallpaperEdits } from "./keptWallpaperEdits";

const report = {
  reportKey: "r1",
  kind: "bug",
  senderName: "Ada",
  title: "It stops",
  sentOn: "2026-12-01",
  words: "Private words",
  attachedFacts: [
    { factKey: "f1", label: "Device", value: "Phone" },
    { factKey: "f2", label: "Version", value: "1" },
  ],
  logLines: [{ lineKey: "l1", text: "A secret line" }],
  pictures: [{ pictureKey: "picture-0", width: 4, height: 3 }],
  shownRevision: 3,
  repository: "a/b",
  sendState: "waiting",
} satisfies FeedbackReports["reports"][number];

test("of a report only the keys of what was removed are kept", () => {
  const saved: FeedbackReports = { reports: [report] };
  const draft = {
    reports: [
      {
        ...report,
        attachedFacts: [report.attachedFacts[1]],
        logLines: [],
        pictures: [],
      },
    ],
  };
  const kept = keptFeedbackEdits.editsOf(saved, draft);
  if (!kept) throw new Error("nothing was kept");
  expect(JSON.stringify(kept)).not.toMatch(/Private|secret|Phone/);
  expect(keptFeedbackEdits.putBack(saved, kept)).toEqual(draft);
  // Somebody changed the report since: its keys may name other lines.
  const changed = { reports: [{ ...report, shownRevision: 4 }] };
  expect(keptFeedbackEdits.putBack(changed, kept)).toEqual(changed);
  expect(keptFeedbackEdits.editsOf(saved, saved)).toBeUndefined();
});

test("edits of galleries come back over what others changed, without the files", () => {
  const gallery = {
    galleryKey: "g1",
    name: "Holiday",
    pictures: [{ pictureKey: "p1" }, { pictureKey: "p2" }],
    deviceKeys: [],
    allHouseholdDevices: false,
    changeEveryMinutes: 5,
    membersMayAdd: false,
  };
  const saved: WallpaperGalleries = {
    galleries: [gallery],
    householdDevices: [],
  };
  const file = new File(["x"], "x.png", { type: "image/png" });
  const kept = keptWallpaperEdits.editsOf(saved, {
    ...saved,
    galleries: [
      {
        ...gallery,
        name: "Summer",
        pictures: [{ pictureKey: "p2" }, { pictureKey: "new-1", file }],
      },
      { ...gallery, galleryKey: "new-2", name: "Winter", pictures: [] },
    ],
  });
  if (!kept) throw new Error("nothing was kept");
  expect(kept.picturesLost).toBe(true);
  const now = {
    ...saved,
    galleries: [
      {
        ...gallery,
        changeEveryMinutes: 60,
        pictures: [...gallery.pictures, { pictureKey: "p3" }],
      },
    ],
  };
  expect(keptWallpaperEdits.putBack(now, kept).galleries).toMatchObject([
    {
      name: "Summer",
      changeEveryMinutes: 60,
      pictures: [{ pictureKey: "p2" }, { pictureKey: "p3" }],
    },
    { name: "Winter", pictures: [] },
  ]);
  expect(keptWallpaperEdits.editsOf(saved, saved)).toBeUndefined();
});

import { HeemIconProvider } from "@heem/assets/icons";
import { renderToString } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { FeedbackView } from "./FeedbackPage";
import { createFakeFeaturesInterface } from "./features";
import { countChanges } from "./useDraft";
import { WallpapersView } from "./WallpapersPage";

const noChange = () => {};

function render(view: React.ReactNode) {
  return renderToString(<HeemIconProvider>{view}</HeemIconProvider>);
}

describe("FeedbackView", () => {
  it("shows the first report as the issue, with Send off for unsaved changes", async () => {
    const feedback = await createFakeFeaturesInterface().loadFeedback();
    const html = render(
      <FeedbackView
        draft={feedback}
        onChange={noChange}
        sending={{
          canSend: true,
          tokenKnown: true,
          unsaved: true,
          onSend: noChange,
          readPicture: async () => "",
          onAddToken: noChange,
          onOpenGithub: noChange,
          onMarkReported: noChange,
          onAddPictures: noChange,
          onLeavePicturesOut: noChange,
        }}
      />,
    );
    expect(html).toContain("The kitchen tablet does not wake when I speak");
    expect(html).toContain("wake word score 0.31");
    expect(html).toMatch(/<button[^>]*disabled[^>]*>[^<]*Send to GitHub/);
  });

  it("saves trimmed facts and logs, and the reload has them", async () => {
    const features = createFakeFeaturesInterface();
    const saved = await features.loadFeedback();
    const draft = structuredClone(saved);
    const first = draft.reports[0];
    if (first) {
      first.attachedFacts = [];
      first.logLines = [];
    }
    expect(countChanges(saved, draft)).toBe(1);

    await features.saveFeedback(draft);
    const reloaded = await features.loadFeedback();
    expect(reloaded.reports[0]?.logLines).toHaveLength(0);
    expect(reloaded.reports[0]?.attachedFacts).toHaveLength(0);
    expect(countChanges(draft, reloaded)).toBe(0);
  });
});

describe("WallpapersView", () => {
  it("shows the galleries and the devices of the first", async () => {
    const wallpapers = await createFakeFeaturesInterface().loadWallpapers();
    const html = render(
      <WallpapersView draft={wallpapers} onChange={noChange} />,
    );
    expect(html).toContain("Family trips");
    expect(html).toContain("Kitchen tablet");
    expect(html).toContain("Every 5 minutes");
  });

  it("saves a new interval and a removed device", async () => {
    const features = createFakeFeaturesInterface();
    const saved = await features.loadWallpapers();
    const draft = structuredClone(saved);
    const first = draft.galleries[0];
    if (first) {
      first.changeEveryMinutes = 1440;
      first.deviceKeys = ["device-1"];
    }
    expect(countChanges(saved, draft)).toBe(1);

    await features.saveWallpapers(draft, saved);
    const reloaded = await features.loadWallpapers();
    expect(reloaded.galleries[0]?.changeEveryMinutes).toBe(1440);
    expect(reloaded.galleries[0]?.deviceKeys).toEqual(["device-1"]);
  });
});

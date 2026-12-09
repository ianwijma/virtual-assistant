import { HeemIconProvider } from "@heem/assets/icons";
import { renderToString } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { BackupsView } from "./BackupsPage";
import { createFakeFeaturesInterface } from "./features";
import { RoutingView } from "./RoutingPage";
import { countChanges } from "./useDraft";

// The pattern for a page test: load the seeded value from the fake, render the
// page's pure `XxxView` with it, and assert one seeded value is on the screen.
// A save test changes a copy, saves it through the fake and loads it again.

const IAN = "ian@home.example";
const noChange = () => {};

function render(view: React.ReactNode) {
  return renderToString(<HeemIconProvider>{view}</HeemIconProvider>);
}

describe("countChanges", () => {
  it("counts fields that differ, one each", () => {
    expect(
      countChanges(
        { quietFrom: "22:00", quietTo: "07:00" },
        { quietFrom: "23:00", quietTo: "07:00" },
      ),
    ).toBe(1);
  });

  it("counts list records added, removed and changed by their key", () => {
    const saved = {
      rules: [
        { ruleKey: "a", how: "sound" },
        { ruleKey: "b", how: "sound" },
      ],
    };
    const draft = {
      rules: [
        { ruleKey: "a", how: "silently" },
        { ruleKey: "c", how: "sound" },
      ],
    };
    // a changed, b removed, c added
    expect(countChanges(saved, draft)).toBe(3);
  });

  it("is zero for equal values", () => {
    const value = { rules: [{ ruleKey: "a" }], quietFrom: "22:00" };
    expect(countChanges(value, structuredClone(value))).toBe(0);
  });
});

describe("RoutingView", () => {
  it("shows the rules and the fallback line", async () => {
    const routing = await createFakeFeaturesInterface().loadRouting(IAN);
    const html = render(<RoutingView draft={routing} onChange={noChange} />);
    expect(html).toContain("Home-office desktop");
    expect(html).toContain("A notification that matches no rule goes to Ian");
  });

  it("saves a changed rule and quiet hours, and the reload has them", async () => {
    const features = createFakeFeaturesInterface();
    const saved = await features.loadRouting(IAN);
    const draft = structuredClone(saved);
    draft.quietFrom = "21:00";
    const firstRule = draft.rules[0];
    if (firstRule) firstRule.how = "spoken";
    expect(countChanges(saved, draft)).toBe(2);

    const stored = await features.saveRouting(IAN, draft);
    const reloaded = await features.loadRouting(IAN);
    expect(reloaded.quietFrom).toBe("21:00");
    expect(reloaded.rules[0]?.how).toBe("spoken");
    expect(countChanges(stored, reloaded)).toBe(0);
  });
});

describe("BackupsView", () => {
  it("shows the copies", async () => {
    const backups = await createFakeFeaturesInterface().loadBackups();
    const html = render(<BackupsView draft={backups} onChange={noChange} />);
    expect(html).toContain("2026-11-14");
    expect(html).toContain("412 MB");
  });

  it("removes a marked copy when saved", async () => {
    const features = createFakeFeaturesInterface();
    const saved = await features.loadBackups();
    const draft = structuredClone(saved);
    const first = draft.copies[0];
    if (first) first.removed = true;
    expect(countChanges(saved, draft)).toBe(1);

    await features.saveBackups(draft);
    const reloaded = await features.loadBackups();
    expect(reloaded.copies).toHaveLength(saved.copies.length - 1);
  });
});

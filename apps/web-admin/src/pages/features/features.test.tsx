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
    expect(html).toContain("Monday to Friday, 09:00 to 17:00");
    // Every window of the quiet hours.
    expect(html).toContain("22:30 to 07:00");
    expect(html).toContain("23:00 to 09:00");
    expect(html).toContain("All day");
  });

  it("saves a changed rule and quiet hours, and the reload has them", async () => {
    const features = createFakeFeaturesInterface();
    const saved = await features.loadRouting(IAN);
    const draft = structuredClone(saved);
    const firstWindow = draft.quietWindows[0];
    if (firstWindow) firstWindow.startMinute = 1260;
    const firstRule = draft.rules[0];
    if (firstRule) firstRule.how = "spoken";
    expect(countChanges(saved, draft)).toBe(2);

    const stored = await features.saveRouting(IAN, draft, saved);
    const reloaded = await features.loadRouting(IAN);
    expect(reloaded.quietWindows[0]?.startMinute).toBe(1260);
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

  it("does not show a small copy as 0 MB", () => {
    const html = render(
      <BackupsView
        draft={{
          autoRemoveAfterDays: 90,
          copies: [
            {
              copyKey: "small",
              madeOn: "2026-12-20 09:05",
              version: "0.1.0",
              sizeBytes: 40_000,
            },
          ],
        }}
        onChange={noChange}
      />,
    );
    expect(html).toContain("40 kB");
  });

  it("removes a copy at once, without a save", async () => {
    const features = createFakeFeaturesInterface();
    const before = await features.loadBackups();
    const first = before.copies[0];
    if (!first) throw new Error("no seeded copy");

    const after = await features.removeBackupCopy(first.copyKey);
    expect(after.copies).toHaveLength(before.copies.length - 1);
    const reloaded = await features.loadBackups();
    expect(reloaded.copies.map((copy) => copy.copyKey)).not.toContain(
      first.copyKey,
    );
  });

  it("offers a Remove action for each copy", async () => {
    const backups = await createFakeFeaturesInterface().loadBackups();
    const html = render(<BackupsView draft={backups} onChange={noChange} />);
    expect(html).toContain("Remove the copy of 2026-11-14");
  });
});

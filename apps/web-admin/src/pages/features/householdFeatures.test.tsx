import { HeemIconProvider } from "@heem/assets/icons";
import { renderToString } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ClipboardView } from "./ClipboardPage";
import { EmailView } from "./EmailPage";
import { createFakeFeaturesInterface } from "./features";
import { ListsView } from "./ListsPage";
import { TimersView } from "./TimersPage";
import { countChanges } from "./useDraft";

const noChange = () => {};

function render(view: React.ReactNode) {
  return renderToString(<HeemIconProvider>{view}</HeemIconProvider>);
}

describe("household pages", () => {
  it("TimersView shows the alarms", async () => {
    const timers = await createFakeFeaturesInterface().loadTimers();
    expect(render(<TimersView draft={timers} onChange={noChange} />)).toContain(
      "07:15 on weekdays",
    );
  });

  it("ListsView shows the entries", async () => {
    const lists = await createFakeFeaturesInterface().loadLists();
    expect(render(<ListsView draft={lists} onChange={noChange} />)).toContain(
      "Oat milk",
    );
  });

  it("EmailView shows the account address", async () => {
    const email = await createFakeFeaturesInterface().loadEmail();
    expect(render(<EmailView draft={email} onChange={noChange} />)).toContain(
      "home@family.example",
    );
  });

  it("ClipboardView warns only when the time gets shorter than the saved one", async () => {
    const clipboard = await createFakeFeaturesInterface().loadClipboard();
    const view = (
      historyLimit: typeof clipboard.historyLimit,
      savedLimit: typeof clipboard.historyLimit,
    ) =>
      render(
        <ClipboardView
          draft={{ ...clipboard, historyLimit }}
          savedLimit={savedLimit}
          onChange={noChange}
        />,
      );
    expect(view("one_month", "forever")).toContain("older than one month");
    expect(view("one_year", "forever")).toContain("older than one year");
    expect(view("one_month", "one_year")).toContain("older than one month");
    expect(view("one_month", "one_month")).not.toContain("Saving removes");
    expect(view("one_year", "one_month")).not.toContain("Saving removes");
    expect(view("forever", "one_year")).not.toContain("Saving removes");
    expect(view("forever", "forever")).toContain("18.2 MB");
  });

  it("saves a renamed alarm and a switch, and the reload has them", async () => {
    const features = createFakeFeaturesInterface();
    const saved = await features.loadTimers();
    const draft = structuredClone(saved);
    const alarm = draft.timers[0];
    if (alarm) {
      alarm.label = "Early run";
      alarm.enabled = false;
    }
    expect(countChanges(saved, draft)).toBe(1);

    const stored = await features.saveTimers(draft);
    const reloaded = await features.loadTimers();
    expect(reloaded.timers[0]?.label).toBe("Early run");
    expect(reloaded.timers[0]?.enabled).toBe(false);
    expect(countChanges(stored, reloaded)).toBe(0);
  });
});

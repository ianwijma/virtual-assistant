import { HeemIconProvider } from "@heem/assets/icons";
import { renderToString } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ClipboardView } from "./ClipboardPage";
import { createFakeFeaturesInterface } from "./features";
import { ListsView } from "./ListsPage";
import { TimersView } from "./TimersPage";

const noChange = () => {};

function render(view: React.ReactNode) {
  return renderToString(<HeemIconProvider>{view}</HeemIconProvider>);
}

describe("household pages", () => {
  it("TimersView names what is set, marks an alarm that is off and counts reminders", async () => {
    const household = await createFakeFeaturesInterface().loadTimers();
    const page = render(<TimersView household={household} />);
    // Those of nobody in particular come first.
    const places = ["Pasta", "Put the bins out", "School run"].map((label) =>
      page.indexOf(label),
    );
    expect(places).not.toContain(-1);
    expect(places).toEqual([...places].sort((a, b) => a - b));
    expect(page).toContain("Alarm, off");
    expect(page).toContain("6 reminders");
    expect(page).toContain("1 reminder<");
    expect(page).toContain("No reminders");
  });

  it("TimersView says so when nothing is set, and names a timer without a label", () => {
    expect(
      render(<TimersView household={{ timers: [], people: [] }} />),
    ).toContain("Nothing set");
    const unnamed = {
      timerKey: "t1",
      kind: "timer" as const,
      label: "",
      personName: "",
      switchedOn: true,
    };
    expect(
      render(<TimersView household={{ timers: [unnamed], people: [] }} />),
    ).toContain("Timer without a name");
  });

  it("ListsView names the household's lists and counts a person's own", async () => {
    const household = await createFakeFeaturesInterface().loadLists();
    const page = render(<ListsView household={household} />);
    expect(page).toContain("Groceries");
    expect(page).toContain("3 entries");
    expect(page).toContain("3 lists, 14 entries");
    expect(page).toContain("1 list, 1 entry<");
    expect(page).toContain("No lists");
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
});

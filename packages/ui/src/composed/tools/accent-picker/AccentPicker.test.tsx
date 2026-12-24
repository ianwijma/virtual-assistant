// @vitest-environment jsdom

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { AccentPicker } from "./AccentPicker";

afterEach(cleanup);

const value = { kind: "accent", accent: "tide" } as const;

// The line under the picker: the hidden height-holder and the line that shows.
function lines() {
  const status = screen
    .getAllByRole("status")
    .find((node) => node.textContent?.includes("Text may be hard to read"));
  const [holder, shown] = [...(status?.children ?? [])];
  return { status, holder: holder?.textContent, shown: shown?.textContent };
}

describe("AccentPicker", () => {
  it("keeps one status line of one height when the colours get hard to read", () => {
    const { rerender } = render(
      <AccentPicker label="Accent" value={value} readable />,
    );
    const before = lines();
    rerender(<AccentPicker label="Accent" value={value} readable={false} />);
    const after = lines();

    expect(after.status).toBe(before.status);
    expect(after.holder).toBe(before.holder);
    expect(before.shown).toBe("Checked: text stays readable");
    expect(after.shown).toBe(before.holder);
  });
});

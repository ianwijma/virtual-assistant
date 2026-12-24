import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { AccentPicker } from "./AccentPicker";
import { builtInAccents } from "./accent-picker";

const render = (readable: boolean) =>
  renderToStaticMarkup(
    <AccentPicker
      label="Accent"
      value={{ kind: "accent", accent: builtInAccents[0] }}
      readable={readable}
    />,
  );

describe("AccentPicker", () => {
  it("keeps the same height for the readable line and the warning", () => {
    // Both lines sit in one grid cell, so the slot is as tall as the taller one.
    for (const readable of [true, false]) {
      const html = render(readable);
      expect(html).toContain('class="grid min-w-[0]"');
      expect(html.split("col-start-1 row-start-1").length - 1).toBe(2);
    }

    // Only the line that shows is seen; the other is hidden, not removed.
    const ok = render(true);
    expect(ok).toContain("Checked: text stays readable");
    expect(ok).toMatch(/<p [^>]*aria-hidden="true"[^>]*invisible/);
    expect(ok).not.toMatch(/<span role="status"[^>]*invisible/);

    const warned = render(false);
    expect(warned).toContain("Text may be hard to read in these colours.");
    expect(warned).toMatch(/<span role="status"[^>]*invisible/);
    expect(warned).not.toMatch(/<p [^>]*invisible/);
  });
});

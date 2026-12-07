import { describe, expect, it } from "vitest";
import { type FocusLayer, removeFocusLayer } from "./layer-stack";

describe("removeFocusLayer", () => {
  it("gives the newest layer's opener back", () => {
    const form: FocusLayer<string> = { opener: "page button" };
    const stack = [form];
    expect(removeFocusLayer(stack, form, () => false)).toBe("page button");
    expect(stack).toEqual([]);
  });

  it("focuses nothing when a lower layer goes, and hands its opener up", () => {
    const form: FocusLayer<string> = { opener: "page button" };
    const prompt: FocusLayer<string> = { opener: "form close" };
    const stack = [form, prompt];
    const insideForm = (target: string) => target.startsWith("form");
    expect(removeFocusLayer(stack, form, insideForm)).toBeNull();
    expect(stack).toEqual([prompt]);
    // The prompt's opener went with the form: it returns to the page instead.
    expect(prompt.opener).toBe("page button");
    expect(removeFocusLayer(stack, prompt, insideForm)).toBe("page button");
  });

  it("keeps the upper opener when it lies outside the layer that goes", () => {
    const form: FocusLayer<string> = { opener: "page button" };
    const prompt: FocusLayer<string> = { opener: "tab bar slot" };
    const stack = [form, prompt];
    removeFocusLayer(stack, form, (target) => target.startsWith("form"));
    expect(prompt.opener).toBe("tab bar slot");
  });
});

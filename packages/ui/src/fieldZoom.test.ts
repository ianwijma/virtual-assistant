// @vitest-environment jsdom
import { afterEach, expect, test, vi } from "vitest";
import { stopFieldZoom } from "./fieldZoom";

const WRITTEN = "width=device-width, initial-scale=1";

afterEach(() => {
  vi.unstubAllGlobals();
  document.head.innerHTML = "";
});

test.each([
  ["an iPhone", true, `${WRITTEN}, maximum-scale=1`],
  ["another browser, where it would stop zooming by hand", false, WRITTEN],
])("the largest scale on %s", (_, isIos, content) => {
  vi.stubGlobal("CSS", { supports: () => isIos });
  document.head.innerHTML = `<meta name="viewport" content="${WRITTEN}" />`;
  stopFieldZoom();
  expect(document.querySelector("meta")?.content).toBe(content);
});

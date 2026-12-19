// @vitest-environment jsdom

import { render, screen } from "@testing-library/react";
import { beforeAll, expect, it } from "vitest";
import { AboutPage } from "./AboutPage";

// jsdom has no matchMedia; the rows ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

// No generated file in the tests: the page falls back to the fixture.
it("shows the Licences screen under the title About", async () => {
  render(<AboutPage />);
  expect(await screen.findByRole("heading", { name: "Licences" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "About" })).toBeTruthy();
});

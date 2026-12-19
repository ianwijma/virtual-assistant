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

// The tests always use the fixture, not the generated file.
it("shows the Licences screen under the title About", async () => {
  render(<AboutPage />);
  expect(await screen.findByRole("heading", { name: "Licences" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "About" })).toBeTruthy();
});

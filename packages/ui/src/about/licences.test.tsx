// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { LicencesScreen } from "./LicencesScreen";
import { licenceListSchema } from "./licences";
import fixture from "./licences.fixture.json";

afterEach(cleanup);

// jsdom has no matchMedia; the row asks for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

describe("licences fixture", () => {
  it("parses as a LicenceList with one entry per group", () => {
    const list = licenceListSchema.parse(fixture);
    expect(list.licence_entries.map((entry) => entry.entry_group)).toEqual([
      "models_and_voices",
      "fonts",
      "icons_and_sounds",
      "libraries",
    ]);
  });

  it("refuses an entry in an unknown group", () => {
    const broken = {
      ...fixture,
      licence_entries: [
        { ...fixture.licence_entries[0], entry_group: "other" },
      ],
    };
    expect(licenceListSchema.safeParse(broken).success).toBe(false);
  });
});

describe("LicencesScreen", () => {
  it("opens a row to its copyright line and full text, and goes back", () => {
    render(<LicencesScreen licenceList={licenceListSchema.parse(fixture)} />);
    expect(screen.queryByText(/Permission is hereby granted/)).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: /Moonshine tiny/ }));
    expect(
      screen.getByText("Speech to text · MIT · by Useful Sensors"),
    ).toBeTruthy();
    expect(screen.getByText("Copyright (c) 2024 Useful Sensors")).toBeTruthy();
    expect(screen.getByText(/Permission is hereby granted/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Licences" }));
    expect(screen.queryByText(/Permission is hereby granted/)).toBeNull();
    expect(screen.getByText("Fonts")).toBeTruthy();
  });

  it("moves the focus to the heading, and back to the opened row", () => {
    render(<LicencesScreen licenceList={licenceListSchema.parse(fixture)} />);
    const row = screen.getByRole("button", { name: /Inter/ });
    fireEvent.click(row);
    expect(document.activeElement).toBe(
      screen.getByRole("heading", { name: "Inter" }),
    );

    fireEvent.click(screen.getByRole("button", { name: "Licences" }));
    expect(document.activeElement).toBe(row);
  });

  it("says so when the list is not part of the build", () => {
    render(<LicencesScreen licenceList={null} />);
    expect(
      screen.getByText("The licence list is not part of this build."),
    ).toBeTruthy();
  });
});

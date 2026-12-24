// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { DeviceAccentPage } from "./DeviceAccentPage";

afterEach(cleanup);

// jsdom has no matchMedia and no ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

test("touching an accent sets it, and following the household clears it", () => {
  let chosen: string | undefined;
  function Host() {
    const [accentName, setAccentName] = useState<string>();
    chosen = accentName;
    return (
      <DeviceAccentPage
        device="desktop"
        accentName={accentName}
        householdAccentName="moss"
        accentWhenFollowing={{ kind: "accent", accent: "cherry" }}
        changed={false}
        onAccentNameChange={setAccentName}
      />
    );
  }
  const { container } = render(<Host />);

  // While following, the preview draws what the device shows (the person's
  // Cherry); the choice still names the household's Moss.
  const drawn = (accent: string) =>
    [...container.querySelectorAll(`.accent-${accent}`)].filter(
      (element) => !element.closest("[role=radio], [role=radiogroup]"),
    ).length;
  expect(drawn("cherry")).toBeGreaterThan(0);
  expect(drawn("moss")).toBe(0);
  expect(
    screen.getByRole("radio", { name: /Follow the household/ }).closest("label")
      ?.textContent,
  ).toContain("Moss");

  // Only this device is previewed, and there are no pairs.
  expect(screen.getByText("This desktop")).toBeTruthy();
  expect(screen.queryByText("This phone")).toBeNull();
  expect(screen.queryByText("Admin panel")).toBeNull();
  expect(screen.queryByText("Pairs that go together")).toBeNull();

  fireEvent.click(screen.getByRole("radio", { name: /Ember/ }));
  expect(chosen).toBe("ember");

  fireEvent.click(screen.getByRole("radio", { name: /Follow the household/ }));
  expect(chosen).toBeUndefined();
});

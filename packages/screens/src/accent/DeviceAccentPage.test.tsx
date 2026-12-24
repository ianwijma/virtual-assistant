// @vitest-environment jsdom

import { mainColourPair, secondColourPair } from "@heem/ui";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { DeviceAccentPage } from "./DeviceAccentPage";
import type { StoredAccent } from "./storedAccent";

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

let chosen: StoredAccent | undefined;

function Host(props: { household: StoredAccent; person?: StoredAccent }) {
  const { household, person } = props;
  const [accent, setAccent] = useState<StoredAccent>();
  chosen = accent;
  return (
    <DeviceAccentPage
      device="desktop"
      accent={accent}
      householdAccent={household}
      accentWhenFollowing={person ?? household}
      changed={false}
      onAccentChange={setAccent}
    />
  );
}

const follow = () =>
  fireEvent.click(screen.getByRole("radio", { name: /Follow the household/ }));

test("touching an accent sets it, and following the household clears it", () => {
  render(<Host household={{ name: "tide" }} />);

  // Only this device is previewed.
  expect(screen.getByText("This desktop")).toBeTruthy();
  expect(screen.queryByText("This phone")).toBeNull();
  expect(screen.queryByText("Admin panel")).toBeNull();

  fireEvent.click(screen.getByRole("radio", { name: /Ember/ }));
  expect(chosen).toEqual({ name: "ember" });

  follow();
  expect(chosen).toBeUndefined();
});

test("the preview draws what the device shows while it follows", () => {
  const { container } = render(
    <Host household={{ name: "moss" }} person={{ name: "cherry" }} />,
  );
  // The preview draws the person's Cherry; the choice names the household's Moss.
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
});

test("a pair or the wheel touched while following becomes the device's own", () => {
  render(<Host household={{ name: "tide" }} />);

  fireEvent.click(screen.getByRole("radio", { name: "#0F7B8A and #F2C14E" }));
  expect(chosen?.colours?.first.light).toBe("#0f7b8a");

  follow();
  fireEvent.click(screen.getByText("Make your own"));
  expect(chosen?.name).toBe("own");
  expect(screen.getByRole("radio", { name: "Your own" })).toBeTruthy();
});

const wheelMade: StoredAccent = {
  name: "own",
  colours: { first: mainColourPair(200), second: secondColourPair(120) },
};

test("the wheel opens on the colours taken over from the household", () => {
  render(<Host household={wheelMade} />);
  fireEvent.click(screen.getByRole("radio", { name: /Its own/ }));
  fireEvent.click(screen.getByText("Change your own"));
  const hues = screen
    .getAllByRole("slider")
    .map((handle) => Number(handle.getAttribute("aria-valuenow")))
    .sort((a, b) => a - b);
  expect(Math.abs(hues[0] - 120)).toBeLessThanOrEqual(2);
  expect(Math.abs(hues[1] - 200)).toBeLessThanOrEqual(2);
});

test("the readable line is about the accent the preview shows", () => {
  const warning = /Text may be hard to read/;
  // Neither white nor near-black reads well on this red.
  const red = { light: "#d1495b", dark: "#d1495b" };
  const hardToRead: StoredAccent = {
    name: "own",
    colours: { first: red, second: red },
  };
  // The picker also holds the warning hidden, to keep the line's height.
  const shown = { ignore: "[aria-hidden] *" };
  render(<Host household={{ name: "moss" }} person={hardToRead} />);
  expect(screen.getByText(warning, shown)).toBeTruthy();
  cleanup();
  render(<Host household={hardToRead} person={{ name: "cherry" }} />);
  expect(screen.queryByText(warning, shown)).toBeNull();
});

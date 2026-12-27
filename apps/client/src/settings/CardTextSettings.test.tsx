// @vitest-environment jsdom

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { CardTextSettings, NewSignInBanner } from "./CardTextSettings";
import { fakeCardTextApi } from "./cardText";

afterEach(cleanup);

// jsdom has none; the menu asks for reduced motion.
window.matchMedia = () =>
  ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }) as unknown as MediaQueryList;

test("the switch acts at once and follows the tray", async () => {
  const api = fakeCardTextApi({ noticing: "never" });
  render(<CardTextSettings api={api} />);
  const toggle = await screen.findByRole("switch");
  expect(screen.getByText(/cannot notice/)).toBeTruthy();
  await act(async () => toggle.click());
  expect((await api.read()).treatedAsShared).toBe(true);
  // Turned off in the tray menu.
  await act(() => api.treatAsShared(false));
  expect(toggle.getAttribute("aria-checked")).toBe("false");
  // Nothing is hidden then, so there is nothing to switch.
  await act(() => api.chooseDetail("everything"));
  expect((toggle as HTMLButtonElement).disabled).toBe(true);
});

test("the sign-in notice shows only when it is needed", async () => {
  const banner = (needsNewSignIn: boolean) =>
    render(
      <NewSignInBanner api={fakeCardTextApi({ needsNewSignIn })} active />,
    );
  banner(true);
  expect(await screen.findByText(/Log out of your computer/)).toBeTruthy();
  cleanup();
  await act(async () => {
    banner(false);
  });
  expect(screen.queryByText(/Log out/)).toBeNull();
});

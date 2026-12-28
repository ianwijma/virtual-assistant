// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AboutYouPage } from "./AboutYouPage";
import { createFakeAboutYouApi } from "./api";

beforeEach(() => {
  // jsdom has neither; the components ask for them.
  window.matchMedia = (query: string) =>
    ({
      media: query,
      matches: false,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});
afterEach(cleanup);

test("a person sees, changes and removes what is known about them", async () => {
  const api = createFakeAboutYouApi();
  const saveDetails = vi.spyOn(api, "saveDetails");
  render(
    <ReducedMotionProvider reduced>
      <AboutYouPage api={api} />
    </ReducedMotionProvider>,
  );
  expect(await screen.findByText("Mila is my daughter.")).toBeTruthy();
  expect(screen.getByText(/^Kept by Juno on/)).toBeTruthy();

  // A cleared field is left out, and the others go along unchanged.
  fireEvent.change(screen.getByLabelText(/What to call you/), {
    target: { value: " " },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(saveDetails).toHaveBeenCalledWith({
      called_name: undefined,
      birthday: "1990-05-14",
      food_to_avoid: "Meat",
    }),
  );

  fireEvent.click(
    screen.getByRole("button", { name: "Remove: Mila is my daughter." }),
  );
  fireEvent.click(await screen.findByRole("button", { name: "Remove" }));
  await waitFor(() =>
    expect(screen.queryByText("Mila is my daughter.")).toBeNull(),
  );
  expect((await api.read()).facts).toHaveLength(1);
});

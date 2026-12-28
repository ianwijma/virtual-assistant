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
    expect(saveDetails).toHaveBeenCalledWith(
      {
        called_name: "Robin",
        birthday: "1990-05-14",
        food_to_avoid: "Meat",
      },
      {
        called_name: undefined,
        birthday: "1990-05-14",
        food_to_avoid: "Meat",
      },
    ),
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

test("nothing can be typed while a save runs, and its answer is what shows", async () => {
  const api = createFakeAboutYouApi();
  const { details, facts } = await api.read();
  type Answer = Awaited<ReturnType<typeof api.saveDetails>>;
  let answer: (value: Answer) => void = () => {};
  const saveDetails = vi
    .spyOn(api, "saveDetails")
    .mockReturnValue(new Promise((resolve) => (answer = resolve)));
  render(
    <ReducedMotionProvider reduced>
      <AboutYouPage api={api} />
    </ReducedMotionProvider>,
  );
  const labels = [/What to call you/, /Birthday/, /What you do not eat/];
  const fields = () =>
    labels.map((label) => screen.getByLabelText<HTMLInputElement>(label));
  fireEvent.change(await screen.findByLabelText(/What you do not eat/), {
    target: { value: "Meat, fish" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(fields().map((field) => field.disabled)).toEqual([true, true, true]);

  // An assistant added a food right after the save: it is in the answer.
  const now = { ...details, food_to_avoid: "Meat, fish, nuts" };
  answer({ isSaved: true, known: { details: now, facts } });
  await screen.findByDisplayValue("Meat, fish, nuts");
  expect(fields().map((field) => field.disabled)).toEqual([
    false,
    false,
    false,
  ]);
  expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
  expect(saveDetails).toHaveBeenCalledTimes(1);
});

test("a food that an assistant added meanwhile shows, and is not typed over", async () => {
  const api = createFakeAboutYouApi();
  const { details, facts } = await api.read();
  const now = { ...details, food_to_avoid: "Meat, nuts" };
  vi.spyOn(api, "saveDetails").mockResolvedValue({
    isSaved: false,
    known: { details: now, facts },
  });
  render(
    <ReducedMotionProvider reduced>
      <AboutYouPage api={api} />
    </ReducedMotionProvider>,
  );
  const type = async (label: RegExp, value: string) =>
    fireEvent.change(await screen.findByLabelText(label), {
      target: { value },
    });
  await type(/What to call you/, "Rob");
  await type(/What you do not eat/, "Meat and fish");
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText(/^Something was added here meanwhile/);
  expect(screen.getByDisplayValue("Meat, nuts")).toBeTruthy();
  expect(screen.getByDisplayValue("Rob")).toBeTruthy();
});

// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
} from "@testing-library/react";
import { type ReactElement, useState } from "react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { FeedbackRows } from "./FeedbackRows";
import { ReportForm } from "./ReportForm";
import { ReportPictures, withAdded } from "./ReportPictures";
import { useFileFeedback } from "./useFileFeedback";

afterEach(cleanup);

// jsdom has no matchMedia; the components ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

const still = (element: ReactElement) => (
  <ReducedMotionProvider reduced>{element}</ReducedMotionProvider>
);

const form = (words: string, failure?: "refused") =>
  still(
    <ReportForm
      kind="bug_report"
      words={words}
      onWordsChange={() => {}}
      pictures={[]}
      onAddPictures={() => {}}
      onRemovePicture={() => {}}
      onSend={() => {}}
      failure={failure}
    />,
  );

const sendIsOff = () =>
  screen.getByRole<HTMLButtonElement>("button", { name: "Send" }).disabled;

test("Send is off without words or with only spaces", () => {
  const { rerender } = render(form(""));
  expect(sendIsOff()).toBe(true);
  rerender(form("  \n "));
  expect(sendIsOff()).toBe(true);
  rerender(form("It stops"));
  expect(sendIsOff()).toBe(false);
});

test("a refused report says so and keeps the words", () => {
  render(form("It stops", "refused"));
  expect(screen.getByRole("alert").textContent).toBe(
    "The report was not sent. Try again.",
  );
  expect(screen.getByRole<HTMLTextAreaElement>("textbox").value).toBe(
    "It stops",
  );
});

test("a picture is added and removed, and the person hears where it can go", async () => {
  function Pictures() {
    const [pictures, setPictures] = useState<readonly string[]>([]);
    return (
      <ReportPictures
        pictures={pictures}
        onAdd={async (adding) => {
          const added = await adding;
          setPictures((before) => withAdded(before, added));
        }}
        onRemove={(index) =>
          setPictures((before) => before.filter((_, other) => other !== index))
        }
        shrink={async (file) => (file.name === "bad" ? undefined : file.name)}
      />
    );
  }
  const { container } = render(still(<Pictures />));
  const picker = container.querySelector("input") as HTMLInputElement;
  const pick = (...names: string[]) =>
    fireEvent.change(picker, {
      target: { files: names.map((name) => new File(["x"], name)) },
    });
  expect(screen.queryByText(/send your pictures/)).toBeNull();
  pick("a", "bad");
  await screen.findByText(/could not be read/);
  expect(screen.getAllByRole("img")).toHaveLength(1);
  pick("b");
  await screen.findByText(/An admin can send your pictures to GitHub/);
  pick("c", "d", "e");
  await screen.findByText("A report takes 4 pictures.");
  expect(screen.getAllByRole("img")).toHaveLength(4);
  fireEvent.click(screen.getByRole("button", { name: "Remove picture 1" }));
  expect(screen.getAllByRole("img")[0]?.getAttribute("src")).toMatch(/,b$/);
});

test("Send waits for a picture, and what is typed meanwhile stays", async () => {
  let ready = (_: readonly string[]) => {};
  const adding = new Promise<readonly string[]>((resolve) => {
    ready = resolve;
  });
  const { result } = renderHook(() => useFileFeedback({} as Bridge, "desktop"));
  const draft = () => result.current.drafts.bug_report;
  act(() => result.current.change("bug_report", { words: "It" }));
  act(() => void result.current.addPictures("bug_report", adding));
  render(
    still(
      <ReportForm
        kind="bug_report"
        {...draft()}
        onWordsChange={() => {}}
        onAddPictures={() => {}}
        onRemovePicture={() => {}}
        onSend={() => {}}
      />,
    ),
  );
  expect(sendIsOff()).toBe(true);
  expect(await result.current.send("bug_report", draft())).toBe(false);
  act(() => result.current.change("bug_report", { words: "It stops" }));
  await act(async () => ready(["a"]));
  expect(draft()).toMatchObject({
    words: "It stops",
    pictures: ["a"],
    preparing: false,
  });
});

test("a waiting row says Waiting to send", () => {
  render(still(<FeedbackRows onOpen={() => {}} waiting={["bug_report"]} />));
  expect(screen.getByText("Waiting to send")).toBeTruthy();
  expect(screen.queryByText("Something does not work")).toBeNull();
});

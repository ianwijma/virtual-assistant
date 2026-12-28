// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { DESTINATIONS } from "../../frame/Frame";
import { MEMBER_DESTINATIONS } from "../member/destinations";
import { HelpPage } from "./HelpPage";
import { LISTED_TOPICS, topicsFor } from "./topics";

// jsdom has no matchMedia; the search field asks for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});
afterEach(cleanup);

/** The source of every screen, without the tests. */
const screens = Object.entries(
  import.meta.glob(
    [
      "../../**/*.{ts,tsx}",
      "../../../../client/src/**/*.{ts,tsx}",
      "../../../../../packages/screens/src/**/*.{ts,tsx}",
      "!**/*.test.*",
      "!**/preview*",
      "!../help/**",
      "!./**",
    ],
    { query: "?raw", import: "default", eager: true },
  ),
)
  .map(([, source]) => source as string)
  .join("\n");

test("every page and every label that a help text names exists", () => {
  for (const role of ["admin", "member"] as const) {
    const pages = role === "admin" ? DESTINATIONS : MEMBER_DESTINATIONS;
    const names = pages.map((page) => page.name);
    for (const { topicKey, pageName } of topicsFor(role)) {
      if (pageName) expect(names, topicKey).toContain(pageName);
    }
  }
  const missing = LISTED_TOPICS.flatMap((topic) =>
    topic.named_labels
      // As the text of an element, or as a word in quotes.
      .filter(
        (label) =>
          !screens.includes(`"${label}"`) &&
          !new RegExp(`>\\s*${label}\\s*<`).test(screens),
      )
      .map((label) => `${topic.topic_key}: ${label}`),
  );
  expect(missing).toEqual([]);
});

test("a search opens the first answer, and its button goes to the page", () => {
  const onOpenPage = vi.fn();
  const show = (role: "admin" | "member") =>
    render(
      <ReducedMotionProvider reduced>
        <HelpPage role={role} onOpenPage={onOpenPage} />
      </ReducedMotionProvider>,
    );
  const search = () =>
    fireEvent.change(screen.getByLabelText("Search help"), {
      target: { value: "quiet hours" },
    });
  show("admin");
  search();
  fireEvent.click(screen.getByRole("button", { name: "Open Notifications" }));
  expect(onOpenPage).toHaveBeenCalledWith("Notifications");
  cleanup();

  show("member");
  search();
  expect(screen.getByText(/^Only an admin of the household/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Open / })).toBeNull();
});

// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { DESTINATIONS } from "../../frame/Frame";
import { MEMBER_DESTINATIONS } from "../member/destinations";
import { HelpPage } from "./HelpPage";
import { LISTED_TOPICS } from "./topics";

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

/** The source of every screen, by its file, without the tests. */
const sources = Object.entries(
  import.meta.glob(
    [
      "../**/*.{ts,tsx}",
      "../../../../../packages/app-frame/src/settings/*.{ts,tsx}",
      "../../../../../packages/screens/src/**/*.{ts,tsx}",
      "!**/*.test.*",
      "!**/preview*",
    ],
    { query: "?raw", import: "default", eager: true },
  ),
).map(([file, source]) => ({
  path: new URL(file, "file:///apps/web-admin/src/pages/help/").pathname,
  source: source as string,
}));

/** The source of one place, a folder or a file: `web-admin/src/pages/assistants`. */
const sourceOf = (place: string) =>
  sources
    .filter(({ path }) => new RegExp(`/${place}[/.]`).test(path))
    .map(({ source }) => source)
    .join("\n");

/** Names that are not of a screen of ours. */
const OTHER_NAMES =
  /\b(Claude Code|Codex|ChatGPT|Claude|Gmail|SearXNG|JSON|Heem|AI|I)\b/g;

const namesOf = (pages: readonly { name: string }[]) =>
  pages.map((page) => page.name);
const ADMINS_PAGES = namesOf(DESTINATIONS);
const MEMBERS_PAGES = namesOf(MEMBER_DESTINATIONS);

test("a label that a help text names is on that screen", () => {
  const missing = LISTED_TOPICS.flatMap((topic) =>
    Object.entries(topic.named_labels).flatMap(([place, labels]) => {
      const source = sourceOf(place);
      // As the text of an element, or as a word in quotes.
      return labels
        .filter(
          (label) =>
            !source.includes(`"${label}"`) &&
            !new RegExp(`>\\s*${label}\\s*<`).test(source),
        )
        .map((label) => `${topic.topic_key}: ${label} in ${place}`);
    }),
  );
  expect(missing).toEqual([]);
});

test("a page that a help text names exists for who reads it", () => {
  for (const topic of LISTED_TOPICS) {
    const { answer, page_name, member_answer, member_page_name } = topic;
    const texts: [string, string | undefined, string[]][] = [
      [answer, page_name, ADMINS_PAGES],
    ];
    if (member_answer !== undefined) {
      texts.push([member_answer, member_page_name, MEMBERS_PAGES]);
    } else if (!topic.is_for_admins) {
      texts.push([answer, page_name, MEMBERS_PAGES]);
    }
    for (const [text, pageName, pages] of texts) {
      if (pageName) expect(pages, topic.topic_key).toContain(pageName);
      for (const [, rest = ""] of text.matchAll(/\bpage (?=([A-Z].*))/g)) {
        const isThere = pages.some((page) =>
          new RegExp(`^${page}\\b`).test(rest),
        );
        expect(isThere, `${topic.topic_key}: page ${rest}`).toBe(true);
      }
    }
  }
});

test("every name in a help text is a page or a label that is checked", () => {
  for (const topic of LISTED_TOPICS) {
    const known = [
      ...ADMINS_PAGES,
      ...MEMBERS_PAGES,
      ...Object.values(topic.named_labels).flat(),
      // On the save bar of every page.
      "Save",
    ].sort((one, other) => other.length - one.length);
    for (const text of [topic.answer, topic.member_answer ?? ""]) {
      const rest = known
        .reduce((left, name) => left.replaceAll(name, "_"), text)
        .replaceAll(OTHER_NAMES, "_");
      // A capital that does not start a sentence.
      expect(rest.match(/[a-z,_] [A-Z]\w*/g), topic.topic_key).toBeNull();
    }
  }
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

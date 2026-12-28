// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { openedLink } from "../openedLink";
import { linkAgain, OtherPersonLink } from "./OtherPersonLink";

afterEach(cleanup);

// jsdom has no matchMedia; the sheet asks for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

async function open(isForSignedInPerson: boolean) {
  const sent: string[] = [];
  const bridge = {
    request: async (type: string) => {
      sent.push(type);
      return {
        type: "admin_link.was_read",
        id: 1,
        body: {
          is_for_signed_in_person: isForSignedInPerson,
          link_person_name: "Bob",
          signed_in_person_name: "Ada",
        },
      } as Envelope;
    },
    on: () => () => {},
    send: () => {},
  } as unknown as Bridge;
  openedLink.adminLink = "token";
  await act(async () => {
    render(
      <ReducedMotionProvider reduced>
        <OtherPersonLink bridge={bridge} device="d1" />
      </ReducedMotionProvider>,
    );
  });
  return sent;
}

test("a link for someone else says who is signed in, and Stay changes nothing", async () => {
  const sent = await open(false);
  expect(screen.getByText("Signed in as Ada")).toBeTruthy();
  expect(screen.getByText(/link you opened is for Bob/)).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "Stay" }));
  expect(sent).toEqual(["admin_link.read"]);
  expect(openedLink.adminLink).toBeUndefined();
});

test("a link for the person who is signed in asks nothing", async () => {
  await open(true);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("Switch opens the same link again, at the same page", () => {
  expect(linkAgain("a+b", "/feedback/r-1")).toBe(
    "/#admin_link=a%2Bb&page=feedback%2Fr-1",
  );
});

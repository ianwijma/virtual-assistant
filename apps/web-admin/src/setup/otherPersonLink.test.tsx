// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { openedLink } from "../openedLink";
import { linkAgain, OtherPersonLink } from "./OtherPersonLink";

vi.mock("./firstRun", () => ({ signOut: async () => {} }));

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

async function open(
  isForSignedInPerson: boolean,
  leave: (go: () => void) => void = (go) => go(),
) {
  const bridge = {
    request: async () =>
      ({
        type: "admin_link.was_read",
        id: 1,
        body: {
          is_for_signed_in_person: isForSignedInPerson,
          link_person_name: "Bob",
          signed_in_person_name: "Ada",
        },
      }) as Envelope,
    on: () => () => {},
    send: () => {},
  } as unknown as Bridge;
  const load = vi.fn();
  openedLink.adminLink = "token";
  openedLink.askedPath = "/feedback/r-1";
  // Ada is a member: the frame led her to her own page.
  history.replaceState(null, "", "/profile");
  await act(async () => {
    render(
      <ReducedMotionProvider reduced>
        <OtherPersonLink
          bridge={bridge}
          device="d1"
          leave={leave}
          load={load}
        />
      </ReducedMotionProvider>,
    );
  });
  return load;
}
const press = (name: string) =>
  userEvent.click(screen.getByRole("button", { name }));

test("a link for someone else says who is signed in, and Stay changes nothing", async () => {
  const load = await open(false);
  expect(screen.getByText("Signed in as Ada")).toBeTruthy();
  expect(screen.getByText(/link you opened is for Bob/)).toBeTruthy();
  await press("Stay");
  expect(load).not.toHaveBeenCalled();
  expect(openedLink.adminLink).toBeUndefined();
});

test("a link for the person who is signed in asks nothing", async () => {
  await open(true);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("Switch goes to the page the link asked for, not to the one that shows", async () => {
  const load = await open(false);
  await press("Switch");
  await waitFor(() =>
    expect(load.mock.calls).toEqual([[linkAgain("token", "/feedback/r-1")]]),
  );
});

test("Switch waits for the question about words that are not saved", async () => {
  let go = () => {};
  const load = await open(false, (then) => {
    go = then;
  });
  await press("Switch");
  // The frame asks now, and nothing lies over its question.
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(load).not.toHaveBeenCalled();
  await act(async () => go());
  await waitFor(() => expect(load).toHaveBeenCalledOnce());
});

test("the link that opens again is whole", () => {
  expect(linkAgain("a+b", "/feedback/r-1")).toBe(
    "/#admin_link=a%2Bb&page=feedback%2Fr-1",
  );
});

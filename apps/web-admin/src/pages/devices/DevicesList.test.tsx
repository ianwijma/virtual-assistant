// @vitest-environment jsdom

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { DevicesList } from "./DevicesList";

afterEach(cleanup);

// jsdom has no matchMedia; a row asks for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

const show = (member: boolean) =>
  render(
    <DevicesList
      member={member}
      devices={[]}
      waiting={[]}
      invites={[]}
      notSignedIn={[{ form: "web_app", connected_at: 0 }, { connected_at: 0 }]}
      onChoose={() => {}}
      onInvite={() => {}}
      onWithdraw={() => {}}
    />,
  );

test("what is not signed in is folded, and its rows cannot be chosen", () => {
  show(false);
  const group = screen.getByText("Not signed in").closest("details");
  expect(group?.open).toBe(false);
  expect(group?.querySelector("summary")?.textContent).toContain("2");
  expect(group?.querySelector("button")).toBeNull();
});

test("a member does not see what is not signed in", () => {
  show(true);
  expect(screen.queryByText("Not signed in")).toBeNull();
});

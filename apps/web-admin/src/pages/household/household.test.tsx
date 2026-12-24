// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { createServerHouseholdAccentApi } from "./api";
import { HouseholdAppearancePage } from "./HouseholdAppearancePage";

// jsdom has no matchMedia; the preview may ask for it.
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

type Reply = { type: string; body: unknown };

/** A server that gives these replies in turn, and can come back. */
function serverWith(replies: (Reply | Promise<Reply>)[]) {
  const sent: Reply[] = [];
  const welcomed = new Set<() => void>();
  const bridge = {
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      return replies.shift();
    },
    on: (_type: string, listener: () => void) => {
      welcomed.add(listener);
      return () => welcomed.delete(listener);
    },
  } as unknown as Bridge;
  const comeBack = () => {
    for (const listener of welcomed) listener();
  };
  return { api: createServerHouseholdAccentApi(bridge), sent, comeBack };
}

const moss: Reply = {
  type: "settings.values",
  body: { values: [{ setting_key: "accent", value: { accent_name: "moss" } }] },
};
const swatch = (name: string) => screen.getByRole("radio", { name });

it("loads the household accent, saves a new one and keeps a denied change", async () => {
  const { api, sent } = serverWith([
    moss,
    { type: "settings.written", body: { denied: [] } },
    { type: "settings.written", body: { denied: ["accent"] } },
  ]);
  const onSaveFailed = vi.fn();
  render(<HouseholdAppearancePage api={api} onSaveFailed={onSaveFailed} />);
  const save = () => screen.getByRole("button", { name: /^save/i });

  await screen.findByText("Household accent");
  expect(swatch("Moss").getAttribute("aria-checked")).toBe("true");

  fireEvent.click(swatch("Ember"));
  fireEvent.click(save());
  await expect
    .poll(() => screen.queryByRole("button", { name: /^save/i }))
    .toBeNull();
  expect(sent[1]).toEqual({
    type: "settings.write",
    body: {
      owner: { type: "household" },
      values: [{ setting_key: "accent", value: { accent_name: "ember" } }],
    },
  });
  expect(onSaveFailed).not.toHaveBeenCalled();

  fireEvent.click(swatch("Blossom"));
  fireEvent.click(save());
  await screen.findByText("The server did not save the accent.");
  expect(swatch("Blossom").getAttribute("aria-checked")).toBe("true");
  expect(save()).toBeTruthy();
  expect(onSaveFailed).toHaveBeenCalledOnce();
});

it("waits for the running save, whose failure does not stop the next one", async () => {
  let answerFirst: (reply: Reply) => void = () => {};
  const { api, sent } = serverWith([
    moss,
    new Promise<Reply>((resolve) => {
      answerFirst = resolve;
    }),
    { type: "settings.written", body: { denied: [] } },
  ]);
  const onSaveFailed = vi.fn();
  const page = (saveRequest: number) => (
    <HouseholdAppearancePage
      api={api}
      saveRequest={saveRequest}
      onSaveFailed={onSaveFailed}
    />
  );
  const { rerender } = render(page(0));
  await screen.findByText("Household accent");
  fireEvent.click(swatch("Ember"));
  rerender(page(1));
  await expect.poll(() => sent.length).toBe(2);
  // The leave sheet asks for another save while the first runs.
  fireEvent.click(swatch("Blossom"));
  rerender(page(2));
  await act(async () => {});
  expect(sent).toHaveLength(2);

  answerFirst({ type: "settings.written", body: { denied: ["accent"] } });
  await expect
    .poll(() => screen.queryByRole("button", { name: /^save/i }))
    .toBeNull();
  expect(sent[2]?.body).toMatchObject({
    values: [{ value: { accent_name: "blossom" } }],
  });
  expect(onSaveFailed).not.toHaveBeenCalled();
});

it("reads the accent again when the server is back after a failed read", async () => {
  const { api, comeBack } = serverWith([
    { type: "session.connect_failed", body: {} },
    moss,
  ]);
  render(<HouseholdAppearancePage api={api} />);
  await screen.findByText("The server did not answer as expected.");
  act(comeBack);
  await screen.findByText("Household accent");
  expect(swatch("Moss").getAttribute("aria-checked")).toBe("true");
  expect(
    screen.queryByText("The server did not answer as expected."),
  ).toBeNull();
});

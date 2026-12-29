// @vitest-environment jsdom

import type { Notification } from "@heem/bridge";
import type { SavedCopyBridge } from "@heem/bridge/saved-copy-worker";
import {
  act,
  cleanup,
  fireEvent,
  render,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { App } from "./App";
import type { CoreEvents } from "./bridge";
import { browserPlatform } from "./browserPlatform";
import { openFakeCore } from "./fakeCore";
import { createTabPlace } from "./tabPlace";

// jsdom has neither; the components ask for them.
globalThis.ResizeObserver = class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
window.matchMedia = (query: string) =>
  ({
    matches: query.includes("min-width"),
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  }) as unknown as MediaQueryList;

afterEach(cleanup);

const notice: Notification = {
  notification_id: "notice",
  owner: { type: "household" },
  kind: "notification",
  source_name: "Juno",
  arrived_at: Date.now(),
  section: "needs_attention",
  needs_answer: false,
  seen_by: [],
  waiting_for_source: false,
  title: "Shopping was shared with you",
  body: "By Sam",
  list_ref: { list_id: "shopping" },
};

test("a touch on the browser's notification opens what its row opens", async () => {
  history.pushState(null, "", "/app/settings/look");
  let tap: (notificationId: string) => void = () => {};
  let deliver: (body: object) => void = () => {};
  // The dev server's home, which the test can also send a notification from.
  const open = async (events: CoreEvents): Promise<SavedCopyBridge> => {
    const bridge = openFakeCore("personal", events);
    return {
      ...bridge,
      on(type, listener) {
        if (type === "notifications.changed") {
          deliver = (body) => listener(body as never, {} as never);
        }
        return bridge.on(type, listener);
      },
    };
  };
  await act(async () => {
    render(
      <App
        place={createTabPlace(undefined, "place")}
        core={{ open, clearCopy: async () => {}, prepareClearing: () => {} }}
        platform={{
          ...browserPlatform,
          watchTappedNotification: (onTap) => {
            tap = onTap;
            return () => {};
          },
        }}
      />,
    );
  });
  const isAt = (path: string) =>
    waitFor(() => expect(window.location.pathname).toBe(path));
  await isAt("/app/settings/look");

  // Before the notification is in the list: the Overview opens, and waits.
  act(() => tap("notice"));
  await isAt("/app/overview");
  act(() => deliver({ notification: notice, delivery_id: "notice" }));
  await isAt("/app/lists/shopping");
  // Opened once: the person can leave.
  await act(async () => {
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
  });
  await isAt("/app/settings/look");
});

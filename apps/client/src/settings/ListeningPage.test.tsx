// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { ListeningPage } from "./ListeningPage";
import {
  fakeListeningApi,
  firstStartStatus,
  type ListeningStatus,
} from "./listening";
import { useListening } from "./useListening";

afterEach(cleanup);

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

function Page({ api }: { api: ReturnType<typeof fakeListeningApi> }) {
  return <ListeningPage listening={useListening(api)} />;
}

const states: Record<string, Partial<ListeningStatus>> = {
  "no key": {},
  "a key the app set itself": { pushToTalkKeys: ["F9"] },
  "a key that was not registered": {
    pushToTalkKeys: ["F9"],
    unregisteredKeys: ["F9"],
  },
  "the system's dialog": { keyChoice: "systemDialog" },
};

test.each(Object.entries(states))(
  "The command to copy shows with %s",
  async (_, status) => {
    const api = fakeListeningApi({ ...firstStartStatus, ...status });
    render(
      <ReducedMotionProvider reduced>
        <Page api={api} />
      </ReducedMotionProvider>,
    );
    const command = await screen.findByLabelText("Command");
    expect((command as HTMLInputElement).value).toBe(
      "heem-client --toggle-microphone",
    );
    expect(screen.getByRole("button", { name: "Copy" })).toBeTruthy();
  },
);

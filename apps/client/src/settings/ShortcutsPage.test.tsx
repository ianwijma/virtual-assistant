// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import {
  commandKeysFromUrl,
  fakeCommandKeysApi,
  firstCommandKeys,
  keyRefusal,
  workingKeys,
} from "./commandKeys";
import { ListeningPage } from "./ListeningPage";
import { fakeListeningApi } from "./listening";
import { ShortcutsPage } from "./ShortcutsPage";
import { useCommandKeys } from "./useCommandKeys";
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

function Page({ api }: { api: ReturnType<typeof fakeCommandKeysApi> }) {
  const commandKeys = useCommandKeys(api);
  return (
    <>
      <ShortcutsPage
        commandKeys={commandKeys}
        pushToTalkKeys={["Control+Shift+Space"]}
      />
      <button type="button" onClick={() => void commandKeys.save()}>
        Save {commandKeys.changeCount}
      </button>
    </>
  );
}

const show = (api: ReturnType<typeof fakeCommandKeysApi>) =>
  render(
    <ReducedMotionProvider reduced>
      <Page api={api} />
    </ReducedMotionProvider>,
  );

const press = (init: { code: string; key: string; shiftKey?: boolean }) => {
  const field = screen.getByRole("textbox", { name: "New key" });
  fireEvent.keyDown(field, { ...init, ctrlKey: true });
  fireEvent.keyUp(field, init);
};

test("a new key is saved, and a key that Heem uses already is refused", async () => {
  const api = fakeCommandKeysApi();
  show(api);
  fireEvent.click(await screen.findByRole("button", { name: "Add a key" }));
  press({ code: "Space", key: " " });
  expect(screen.getByRole("alert").textContent).toMatch(/opens the launcher/);
  press({ code: "Space", key: " ", shiftKey: true });
  expect(screen.getByRole("alert").textContent).toMatch(/push-to-talk key/);
  // The keyboard went to another window with Ctrl down: its release is lost.
  const field = screen.getByRole("textbox", { name: "New key" });
  fireEvent.keyDown(field, {
    code: "ControlLeft",
    key: "Control",
    ctrlKey: true,
  });
  fireEvent.blur(field);
  press({ code: "KeyM", key: "m" });
  fireEvent.click(await screen.findByRole("button", { name: "Save 1" }));
  await screen.findByRole("button", { name: "Save 0" });
  expect(workingKeys(await api.read(), "toggle_mute")).toEqual(["Ctrl", "M"]);
  expect(workingKeys(await api.read(), "open_launcher")).toEqual([
    "Ctrl",
    "Space",
  ]);
});

test("a mute key and a push-to-talk key are not part of each other", async () => {
  const { shortcuts } = firstCommandKeys;
  const refusal = (key: string, command: "toggle_mute" | "open_launcher") =>
    keyRefusal(key, command, shortcuts, ["Control+Shift+KeyM"]);
  expect(refusal("Control+KeyM", "toggle_mute")).toMatch(
    /Ctrl M and Ctrl Shift M are part of each other/,
  );
  expect(refusal("Control+Alt+KeyM", "toggle_mute")).toBeUndefined();
  // The talk key closes the launcher again, so that one may.
  expect(refusal("Control+KeyM", "open_launcher")).toBeUndefined();

  // The other way round, on the Listening page.
  const api = fakeListeningApi();
  const Listening = () => (
    <ListeningPage listening={useListening(api)} muteKey="Control+KeyM" />
  );
  render(
    <ReducedMotionProvider reduced>
      <Listening />
    </ReducedMotionProvider>,
  );
  fireEvent.click(await screen.findByRole("button", { name: "Add a key" }));
  press({ code: "KeyM", key: "M", shiftKey: true });
  expect(screen.getByRole("alert").textContent).toMatch(/part of each other/);
});

test("a key the desktop did not take is named, and nowhere shown as working", async () => {
  const status = commandKeysFromUrl("?shortcuts=not-registered");
  expect(workingKeys(status, "open_launcher")).toBeUndefined();
  show(fakeCommandKeysApi(status));
  await screen.findByText(/Ctrl Space could not be registered/);
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  await waitFor(() =>
    expect(screen.queryByText(/could not be registered/)).toBeNull(),
  );
});

test("without a microphone there is no mute to give a key", async () => {
  show(fakeCommandKeysApi({ ...firstCommandKeys, canMute: false }));
  await screen.findByText("Open the launcher");
  expect(screen.queryByText("Mute the microphone")).toBeNull();
});

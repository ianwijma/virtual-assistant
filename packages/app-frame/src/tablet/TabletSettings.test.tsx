// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { createResetRunner, type ResetRunner } from "@heem/screens";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { PlatformProvider } from "../platform/PlatformProvider";
import { fakePlatform } from "../platform/platform.fake";
import { bridgeSettingsStore } from "../settings/bridgeStore";
import type { SettingsStore } from "../settings/store";
import { TabletSettings } from "./TabletSettings";

vi.mock("../setup/device-form", () => ({ deviceForm: () => "tablet" }));
const platform = fakePlatform();

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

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

function setting(key: string, value: unknown) {
  return {
    setting_key: key,
    value,
    version: 1,
    owner: { type: "device", device: "d1" },
  };
}

/** A bridge whose settings read says the tablet goes dark by the hours. */
function fakeBridge(validForSeconds = 300, removal = "devices.done") {
  const request = vi.fn(async (type: string, _body?: unknown) => {
    if (type === "devices.revoke") return { type: removal, body: {} };
    if (type === "device_copy.identity_read")
      return { type: "device_copy.identity", body: { device_id: "d1" } };
    if (type === "admin_confirmation.request_code")
      return { type: "admin_confirmation.code_requested", body: {} };
    if (type === "admin_confirmation.check_code")
      return {
        type: "admin_confirmation.accepted",
        body: { valid_for_seconds: validForSeconds },
      };
    if (type === "device_copy.settings_read")
      return {
        body: {
          settings: [
            setting("light_and_dark", "time_of_day"),
            setting("night_screen", {
              night_screen: "figure_asleep",
              night_starts_at: "21:00",
              night_ends_at: "07:00",
            }),
          ],
          waiting_changes: [],
        },
      };
    return { body: { results: [] } };
  });
  const listeners: [string, (body?: unknown) => void][] = [];
  const on = (type: string, listener: (body?: unknown) => void) => {
    listeners.push([type, listener]);
    return () => {};
  };
  /** Hands the page a message the server sends by itself. */
  const emit = (type: string, body?: unknown) =>
    act(() => {
      for (const [heard, listener] of listeners)
        if (heard === type) listener(body);
    });
  const bridge = { request, on } as unknown as Bridge;
  return { bridge, request, emit };
}

/** A runner as the app keeps one; by default `begin` never ends. */
const runnerFor = (bridge: Bridge, begin = () => new Promise<void>(() => {})) =>
  createResetRunner({ bridge, begin, restart: async () => {} });

function settings(
  bridge: Bridge,
  signedIn = true,
  runner: ResetRunner = runnerFor(bridge),
) {
  const reset = { runner, deviceId: "d1", signedIn };
  let store = stores.get(bridge);
  if (!store) {
    store = bridgeSettingsStore(bridge, { type: "device", device: "d1" });
    stores.set(bridge, store);
  }
  const accent = {
    store,
    householdAccent: { name: "tide" },
    accentWhenFollowing: { name: "tide" },
  };
  return (
    <PlatformProvider platform={platform}>
      <TabletSettings
        bridge={bridge}
        reset={reset}
        accent={accent}
        onClose={() => {}}
      />
    </PlatformProvider>
  );
}

/** One store for each bridge, as the app keeps one. */
const stores = new WeakMap<Bridge, SettingsStore>();

// The row shows once the accent is read.
const accentRow = () => screen.findByRole("button", { name: /^Accent/ });

/** Confirms from "For an admin", waits for it, and opens the accent's page. */
async function openAccentAfterCode() {
  await confirmAsAdmin();
  await screen.findByRole("button", { name: /Reset this app/ });
  fireEvent.click(await accentRow());
}

/** Opens the accent's page after a code, chooses Ember and saves. */
async function saveEmber(beforeSave = () => {}) {
  await openAccentAfterCode();
  fireEvent.click(await screen.findByRole("radio", { name: /Ember/ }));
  beforeSave();
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
}

const savesOf = (request: ReturnType<typeof fakeBridge>["request"]) =>
  request.mock.calls.filter(([type]) => type === "device_copy.settings_save");

const emberSave = {
  changes: [
    {
      owner: { type: "device", device: "d1" },
      setting_key: "accent",
      value: { accent_name: "ember" },
    },
  ],
};

test("settings that cannot be read leave the way back and to an admin", async () => {
  const { bridge, request } = fakeBridge();
  const answer = request.getMockImplementation();
  request.mockImplementation(async (type, body) => {
    if (type === "device_copy.settings_read") throw new Error("unreadable");
    return answer?.(type, body) as never;
  });
  render(settings(bridge));
  await screen.findByRole("button", { name: "For an admin" });
  expect(screen.queryByRole("button", { name: "Back" })).not.toBeNull();
  expect(screen.queryByText("Night screen")).toBeNull();
});

test("the Accent row shows without a code, and out of reach too", async () => {
  const { bridge } = fakeBridge();
  render(settings(bridge));
  await screen.findByRole("button", { name: "For an admin" });
  await accentRow();
  expect(screen.queryByText("Follows the household (Tide)")).not.toBeNull();
  cleanup();

  vi.useFakeTimers();
  render(settings(bridge, false));
  await act(() => vi.advanceTimersByTimeAsync(0));
  await act(() => vi.advanceTimersByTimeAsync(10_100));
  expect(action(/Reset this app/)).not.toBeNull();
  expect(action(/^Accent/)).not.toBeNull();
});

const ember = () => screen.queryByRole("radio", { name: /Ember/ });
const sendCodeButton = () =>
  screen.queryByRole("button", { name: "Send code" });

test("the Accent row asks for a code first, then opens its page", async () => {
  const { bridge } = fakeBridge();
  render(settings(bridge));
  fireEvent.click(await accentRow());
  expect(sendCodeButton()).not.toBeNull();
  expect(ember()).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await vi.waitFor(() => expect(sendCodeButton()).toBeNull());
  expect(row()).not.toBeNull();
  expect(ember()).toBeNull();

  fireEvent.click(await accentRow());
  await enterCode();
  await screen.findByRole("radio", { name: /Ember/ });

  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  await vi.waitFor(() => expect(ember()).toBeNull());
  fireEvent.click(await accentRow());
  await screen.findByRole("radio", { name: /Ember/ });
  expect(sendCodeButton()).toBeNull();
});

test('a code from "For an admin" does not open the accent page', async () => {
  const { bridge } = fakeBridge();
  render(settings(bridge));
  // A sheet the accent row asked for, cancelled, leaves nothing behind.
  fireEvent.click(await accentRow());
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await vi.waitFor(() => expect(sendCodeButton()).toBeNull());

  await confirmAsAdmin();
  await screen.findByRole("button", { name: /Reset this app/ });
  expect(ember()).toBeNull();
});

test("a chosen accent is saved for this device", async () => {
  const { bridge, request } = fakeBridge();
  render(settings(bridge));
  await saveEmber();
  await vi.waitFor(() => expect(savesOf(request).length).toBe(1));
  expect(savesOf(request)[0]?.[1]).toEqual(emberSave);
});

test("a denied save asks for a code, and then saves again", async () => {
  // The first confirmation ends while the accent's page is open.
  const { bridge, request } = fakeBridge(0.2);
  const answered = request.getMockImplementation();
  let outcome: { type: string; version?: number } = { type: "denied" };
  request.mockImplementation(async (type, body) => {
    if (type === "device_copy.settings_save")
      return {
        body: { results: [{ setting_key: "accent", outcome }] },
      } as never;
    if (type === "admin_confirmation.check_code" && outcome.type === "applied")
      return {
        type: "admin_confirmation.accepted",
        body: { valid_for_seconds: 300 },
      } as never;
    return answered?.(type, body) as never;
  });
  render(settings(bridge));
  await saveEmber();

  await screen.findByText("An admin has to confirm again. Nothing was saved.");
  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 300)));
  const chosen = screen.getByRole("radio", { name: /Ember/ });
  expect(chosen.getAttribute("aria-checked")).toBe("true");
  expect(savesOf(request).length).toBe(1);

  outcome = { type: "applied", version: 2 };
  fireEvent.click(screen.getByRole("button", { name: "Send code" }));
  fireEvent.change(await screen.findByLabelText("An admin's code"), {
    target: { value: "123456" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
  await vi.waitFor(() => expect(savesOf(request).length).toBe(2));
  expect(savesOf(request)[1]?.[1]).toEqual(emberSave);
  // The new code renewed the confirmation of the settings too.
  fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
  await screen.findByRole("button", { name: /^Accent/ });
  expect(row()).toBeNull();
  // The page handled the denial: the row says nothing about it.
  expect(screen.queryByText(/Accent was not changed/)).toBeNull();
});

test("a kept save left behind shows by the row, and so does its denial", async () => {
  const { bridge, request, emit } = fakeBridge();
  const answered = request.getMockImplementation();
  // What the core keeps until the server answers.
  let kept: unknown[] = [];
  request.mockImplementation(async (type, body) => {
    if (type === "device_copy.settings_save") {
      kept = [
        {
          owner: { type: "device", device: "d1" },
          setting_key: "accent",
          value: { accent_name: "ember" },
        },
      ];
      return {
        body: {
          results: [{ setting_key: "accent", outcome: { type: "waiting" } }],
        },
      } as never;
    }
    if (type === "device_copy.settings_read")
      return { body: { settings: [], waiting_changes: kept } } as never;
    return answered?.(type, body) as never;
  });
  render(settings(bridge));
  await openAccentAfterCode();
  fireEvent.click(await screen.findByRole("radio", { name: /Ember/ }));
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  const saves = await screen.findAllByRole("button", { name: "Save" });
  fireEvent.click(saves.at(-1) as HTMLElement);
  await vi.waitFor(() => expect(savesOf(request).length).toBe(1));
  await act(async () => {});

  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  await vi.waitFor(() => expect(ember()).toBeNull());
  await screen.findByText(/Waiting to send/);

  kept = [];
  await emit("device_copy.settings_changed", {
    results: [{ setting_key: "accent", outcome: { type: "denied" } }],
  });
  await screen.findByText(/Accent was not changed/);
});

test("a confirmation wanted again waits until the accent page closes", async () => {
  const { bridge } = fakeBridge();
  let snapshot = runnerFor(bridge).getSnapshot();
  const listeners = new Set<() => void>();
  const runner: ResetRunner = {
    ...runnerFor(bridge),
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    getSnapshot: () => snapshot,
    dismiss: () => {},
  };
  render(settings(bridge, true, runner));
  await openAccentAfterCode();
  await screen.findByRole("radio", { name: /Ember/ });

  act(() => {
    snapshot = {
      ...snapshot,
      failed: { kind: "sign_out", failure: "confirmation_needed" },
    };
    for (const listener of listeners) listener();
  });
  expect(sendCodeButton()).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  await vi.waitFor(() => expect(sendCodeButton()).not.toBeNull());
});

test("a Save to leave stays while kept, and a later denial asks for a code", async () => {
  const { bridge, request, emit } = fakeBridge();
  const answered = request.getMockImplementation();
  request.mockImplementation(async (type, body) => {
    if (type === "device_copy.settings_save")
      return {
        body: {
          results: [{ setting_key: "accent", outcome: { type: "waiting" } }],
        },
      } as never;
    return answered?.(type, body) as never;
  });
  render(settings(bridge));
  await openAccentAfterCode();
  fireEvent.click(await screen.findByRole("radio", { name: /Ember/ }));
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  const saves = await screen.findAllByRole("button", { name: "Save" });
  fireEvent.click(saves.at(-1) as HTMLElement);
  await vi.waitFor(() => expect(savesOf(request).length).toBe(1));
  await act(async () => {});
  expect(screen.queryByRole("radio", { name: /Ember/ })).not.toBeNull();

  await emit("device_copy.settings_changed", {
    results: [{ setting_key: "accent", outcome: { type: "denied" } }],
  });
  await screen.findByText("An admin has to confirm again. Nothing was saved.");
  const chosen = screen.getByRole("radio", { name: /Ember/, hidden: true });
  expect(chosen.getAttribute("aria-checked")).toBe("true");
});

test("not signed in, Save sends nothing", async () => {
  const { bridge, request } = fakeBridge();
  const view = render(settings(bridge));
  await saveEmber(() => view.rerender(settings(bridge, false)));
  await screen.findByText("Home cannot be reached. Try again.");
  expect(savesOf(request).length).toBe(0);
});

const row = () => screen.queryByRole("button", { name: "For an admin" });
const action = (name: RegExp) => screen.queryByRole("button", { name });

/** Goes through the sheet with a code the fake server accepts. */
async function confirmAsAdmin() {
  fireEvent.click(await screen.findByRole("button", { name: "For an admin" }));
  await enterCode();
}

/** In the open sheet: asks for a code and enters it. */
async function enterCode() {
  fireEvent.click(screen.getByRole("button", { name: "Send code" }));
  fireEvent.change(await screen.findByLabelText("An admin's code"), {
    target: { value: "123456" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
}

test("without a code there is only the row, and the actions end with the confirmation", async () => {
  const { bridge } = fakeBridge(0.2);
  render(settings(bridge));
  await screen.findByRole("button", { name: "For an admin" });
  expect(action(/Reset this app/)).toBeNull();
  expect(action(/Sign out/)).toBeNull();

  await confirmAsAdmin();
  await screen.findByRole("button", { name: /Reset this app/ });
  expect(action(/Sign out.*Removes this tablet/)).not.toBeNull();
  expect(row()).toBeNull();

  await screen.findByRole("button", { name: "For an admin" });
  expect(action(/Reset this app/)).toBeNull();
});

test("out of reach for 10 seconds shows both actions, sign out closed", async () => {
  vi.useFakeTimers();
  const { bridge } = fakeBridge();
  render(settings(bridge, false));
  // The settings are read first; the wait starts when they show.
  await act(() => vi.advanceTimersByTimeAsync(0));
  await act(() => vi.advanceTimersByTimeAsync(9_900));
  expect(row()).not.toBeNull();
  expect(action(/Reset this app/)).toBeNull();
  await act(() => vi.advanceTimersByTimeAsync(200));
  expect(row()).toBeNull();
  expect(action(/Reset this app/)).not.toBeNull();
  const signOut = action(/Sign out.*Needs home/) as HTMLElement;
  expect(signOut.getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(signOut);
  expect(screen.queryByPlaceholderText("Type it here")).toBeNull();
});

test.each([
  ["Reset this app", "Reset"],
  ["Sign out", "Sign out"],
])("%s: an admin has to confirm again", async (title, word) => {
  const { bridge } = fakeBridge(300, "admin_confirmation.needed");
  // The app's side may not clear anything after that answer.
  const refusing = runnerFor(bridge, () => Promise.reject(new Error("no")));
  render(settings(bridge, true, refusing));
  await confirmAsAdmin();
  fireEvent.click(
    await screen.findByRole("button", { name: new RegExp(title) }),
  );
  fireEvent.change(screen.getByPlaceholderText("Type it here"), {
    target: { value: word },
  });
  fireEvent.click(screen.getByRole("button", { name: title }));

  await screen.findByText(
    "An admin has to confirm again. Nothing was cleared.",
  );
  expect(screen.queryByRole("button", { name: "Send code" })).not.toBeNull();
  expect(screen.queryByText("Dangerous actions")).toBeNull();
});

test("the section stays while an action works, without a connection too", async () => {
  const { bridge } = fakeBridge();
  const runner = runnerFor(bridge);
  const view = render(settings(bridge, true, runner));
  await confirmAsAdmin();
  fireEvent.click(
    await screen.findByRole("button", { name: /Reset this app/ }),
  );
  fireEvent.change(screen.getByPlaceholderText("Type it here"), {
    target: { value: "Reset" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Reset this app" }));

  vi.useFakeTimers();
  view.rerender(settings(bridge, false, runner));
  await act(() => vi.advanceTimersByTimeAsync(5_000));
  expect(screen.queryByText(/Resetting this app/)).not.toBeNull();
  expect(screen.queryByText("Sign out")).not.toBeNull();
  expect(row()).toBeNull();
});

test("a reconnect drops the confirmation, and a code answer from before it", async () => {
  const welcome = { server_version: "1", household_name: "Home" };
  const { bridge, request, emit } = fakeBridge();
  render(settings(bridge));
  await confirmAsAdmin();
  await screen.findByRole("button", { name: /Reset this app/ });
  // The page never saw the connection go: only the new welcome.
  await emit("session.welcome", welcome);
  expect(action(/Reset this app/)).toBeNull();

  const answered = request.getMockImplementation();
  let answer = () => {};
  request.mockImplementation(async (type, body) => {
    if (type === "admin_confirmation.check_code")
      await new Promise<void>((resolve) => {
        answer = resolve;
      });
    return answered?.(type, body) as never;
  });
  await confirmAsAdmin();
  await emit("session.welcome", welcome);
  await act(async () => answer());
  expect(action(/Reset this app/)).toBeNull();
  expect(row()).not.toBeNull();
});

test("picking the dark and light hours saves them with the night screen", async () => {
  const { bridge, request } = fakeBridge();
  render(settings(bridge));

  const pick = async (field: string, option: string) => {
    fireEvent.click(await screen.findByRole("combobox", { name: field }));
    fireEvent.click(await screen.findByRole("option", { name: option }));
  };
  await pick("Dark from hour", "22");
  await pick("Dark from minute", ":30");
  await pick("Light from hour", "06");
  await pick("Light from minute", ":15");

  await vi.waitFor(() => {
    const saves = request.mock.calls.filter(
      ([type]) => type === "device_copy.settings_save",
    );
    expect(saves.length).toBe(4);
    const last = saves.at(-1)?.[1] as {
      changes: { setting_key: string; value: unknown }[];
    };
    expect(last.changes[0]?.setting_key).toBe("night_screen");
    expect(last.changes[0]?.value).toEqual({
      night_screen: "figure_asleep",
      night_starts_at: "22:30",
      night_ends_at: "06:15",
    });
  });
});

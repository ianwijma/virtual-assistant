// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, DeviceForm, SettingValue } from "@heem/bridge";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createDevicesApi } from "./api";
import { DevicePage } from "./DevicePage";
import { groupsOf } from "./deviceSettings";

afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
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

/** A server with one household tablet; it keeps what is written. */
function tablet(listsRead = true, pinned: SettingValue[] = []) {
  const written: SettingValue[] = [];
  const answers: Record<string, [string, unknown]> = {
    "devices.get": [
      "devices.record",
      {
        device: {
          device: "d1",
          name: "Kitchen tablet",
          kind: "household",
          form: "tablet",
          registered_at: 0,
          revoked: false,
          connected: true,
        },
        capabilities: {},
        assistants: [],
      },
    ],
    "rooms.list": ["rooms.listed", { rooms: [] }],
    "settings.read": ["settings.values", { values: pinned }],
    "settings.write": ["settings.written", { denied: [] }],
    "lists.household_names_read": listsRead
      ? [
          "lists.household_names",
          { lists: [{ list_id: "l1", list_name: "Shopping" }] },
        ]
      : ["admin.refused", { reason: "service_failed" }],
  };
  const bridge = {
    request: async (type: string, body: { values?: SettingValue[] }) => {
      if (type === "settings.write") written.push(...(body.values ?? []));
      const [answer, value] = answers[type];
      return { type: answer, body: value };
    },
  } as unknown as Bridge;
  const open = () =>
    render(
      <HeemIconProvider>
        <DevicePage
          api={createDevicesApi(bridge)}
          device="d1"
          onChanged={() => {}}
          onRemoved={() => {}}
        />
      </HeemIconProvider>,
    );
  return { open, written };
}

test("a list takes the place of an area, and four are needed to save", async () => {
  const user = userEvent.setup();
  const { open, written } = tablet();
  open();
  await user.click(
    await screen.findByRole("button", { name: "Take Timeline off the bar" }),
  );
  await user.click(screen.getByRole("button", { name: "Save" }));
  screen.getByText("Pick four areas for the bar first.");
  expect(written).toEqual([]);

  await user.click(
    screen.getByRole("button", { name: "Put Shopping on the bar" }),
  );
  await user.click(screen.getByRole("switch", { name: "Kiosk mode" }));
  await user.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(written).toEqual([
      {
        setting_key: "pinned_areas",
        value: [
          { pin_position: 1, pinned_kind: "area", pinned_key: "assistant" },
          { pin_position: 2, pinned_kind: "area", pinned_key: "lists" },
          { pin_position: 3, pinned_kind: "list", pinned_key: "l1" },
          { pin_position: 4, pinned_kind: "area", pinned_key: "chat" },
        ],
      },
      { setting_key: "kiosk_mode", value: false },
    ]),
  );
});

test("lists that could not be read are not called gone", async () => {
  const pinned = {
    setting_key: "pinned_areas",
    value: [{ pin_position: 1, pinned_kind: "list", pinned_key: "l1" }],
  };
  tablet(false, [pinned]).open();
  await screen.findByText("The household's lists could not be read.");
  screen.getByRole("button", { name: "Take A list off the bar" });
  expect(screen.queryByText("A list that is gone")).toBeNull();
});

test("what was typed is there after the browser loaded the page again", async () => {
  const user = userEvent.setup();
  const { open } = tablet();
  open();
  await user.type(await screen.findByLabelText("Room"), "Kitchen");
  await user.click(screen.getByRole("switch", { name: "Kiosk mode" }));
  // The browser throws the page away: nothing of it runs any more.
  const kept = { ...sessionStorage };
  cleanup();
  for (const [key, value] of Object.entries(kept))
    sessionStorage.setItem(key, value);
  open();
  // The label of a changed field also says "changed".
  expect(await screen.findByLabelText(/^Room/)).toHaveProperty(
    "value",
    "Kitchen",
  );
  screen.getByText("2 changes");
});

test("a device gets its own pause and interruption numbers, and one that does not fit is not sent", async () => {
  const user = userEvent.setup();
  const { open, written } = tablet();
  open();
  await user.click(await screen.findByRole("radio", { name: "Long" }));
  await user.click(
    screen.getByRole("button", { name: /When you talk over an answer/ }),
  );
  const pause = screen.getByLabelText(/^Heem stops talking after/);
  await user.clear(pause);
  await user.type(pause, "20");
  await user.click(screen.getByRole("button", { name: "Save" }));
  screen.getByText("From 0.1 to 10 seconds.");
  expect(written).toEqual([]);

  await user.clear(pause);
  await user.type(pause, "1.2");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(written).toEqual([
      { setting_key: "turn_end_silence_ms", value: 1500 },
      {
        setting_key: "interruption_numbers",
        value: {
          interruption_pause_after_ms: 1200,
          interruption_silence_reset_ms: 500,
          interruption_resume_after_ms: 4000,
        },
      },
    ]),
  );
});

test("a computer has no kiosk mode, and only a phone vibrates", () => {
  const keys = (kind: "household" | "personal", form?: DeviceForm) =>
    groupsOf(kind, form).flatMap((group) => group.lines.map((one) => one.key));
  expect(keys("household", "desktop")).not.toContain("kiosk_mode");
  expect(keys("household", "desktop")).toContain("pinned_areas");
  expect(keys("household", "phone")).toEqual(
    expect.arrayContaining(["kiosk_mode", "vibration", "pinned_areas"]),
  );
  expect(keys("household", "tablet")).not.toContain("vibration");
  expect(keys("personal", "phone")).toEqual([
    "vibration",
    "chat_text_size",
    "conversation_silence_seconds",
    "turn_end_silence_ms",
    "interruption_numbers",
  ]);
  expect(keys("personal", "desktop")).toEqual([
    "chat_text_size",
    "conversation_silence_seconds",
    "turn_end_silence_ms",
    "interruption_numbers",
  ]);
  // Only its owner is shown whether their own device listens on.
  const own = groupsOf("personal", "phone", true).flatMap((group) =>
    group.lines.map((one) => one.key),
  );
  expect(own).toContain("conversation_mode");
});

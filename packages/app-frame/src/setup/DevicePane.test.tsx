// @vitest-environment jsdom

import type { Bridge, ExistingDevice } from "@heem/bridge";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { onDevice } from "../platform/platform.fake";
import { DeviceNameField } from "./DeviceNameField";
import { DevicePane } from "./DevicePane";

afterEach(cleanup);

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = () =>
    ({
      matches: false,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

const device = (
  key: string,
  device_name: string,
  room_name: string | undefined,
  connected = false,
): ExistingDevice => ({
  device: key,
  device_name,
  room_name,
  form: "phone",
  registered_at: Date.UTC(2026, 11, 12, 12),
  connected,
});
const listed = [
  device("a", "Old phone", "Bedroom"),
  device("b", "iPhone", "Living room", true),
  device("c", "Laptop", undefined),
];

type Answer = [type: string, body: object];

/** The pane on a home with these answers, which can change, on this device. */
async function openPane(
  changed: Record<string, Answer> = {},
  parts?: Parameters<typeof onDevice>[0],
) {
  const answers: Record<string, Answer> = {
    "signin.devices_list": ["signin.devices", { devices: listed }],
    "rooms.list": [
      "rooms.listed",
      { rooms: [{ room: "1", room_name: "Bedroom" }] },
    ],
    "signin.register": ["signin.granted", { credential: "c", device: "a" }],
    ...changed,
  };
  const request = vi.fn(async (type: string, _body: unknown) => {
    const [answered, body] = answers[type] ?? ["permission.denied", {}];
    return { type: answered, id: 1, body };
  });
  const onGranted = vi.fn();
  await act(async () => {
    render(
      <DevicePane
        bridge={{ request, on: () => () => {} } as unknown as Bridge}
        step={3}
        steps={4}
        walk={false}
        kind="personal"
        onGranted={onGranted}
      />,
      { wrapper: onDevice(parts) },
    );
  });
  return {
    answers,
    onGranted,
    bodiesOf: (type: string) =>
      request.mock.calls.filter(([one]) => one === type).map(([, b]) => b),
  };
}

const nameField = () =>
  screen.getByLabelText("Device name") as HTMLInputElement;
const roomField = () => screen.getByLabelText("Room") as HTMLInputElement;
const type = (value: string) =>
  fireEvent.change(nameField(), { target: { value } });
const lines = () => screen.queryAllByRole("option");
const choose = (name: RegExp) =>
  fireEvent.click(screen.getByRole("option", { name }));
const canContinue = () =>
  !(screen.getByRole("button", { name: "Continue" }) as HTMLButtonElement)
    .disabled;
const press = (name: string) =>
  act(async () => {
    fireEvent.click(screen.getByRole("button", { name }));
  });

test("a chosen device brings its room, and another text takes the choice back", async () => {
  const { bodiesOf, onGranted } = await openPane();
  fireEvent.focus(nameField());
  expect(lines()).toHaveLength(4);
  expect(lines()[0]?.textContent).toContain("Bedroom · added 12 Dec");
  // A new device needs a name.
  choose(/Create new device/);
  expect(canContinue()).toBe(false);

  // By name only: a room is not searched.
  type("bedroom");
  expect(lines()).toHaveLength(1);
  type("phone");
  expect(lines()).toHaveLength(3);
  expect(canContinue()).toBe(false);
  // The first line, with the keyboard.
  fireEvent.keyDown(nameField(), { key: "ArrowDown" });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  expect(nameField().value).toBe("Old phone");
  expect(roomField().value).toBe("Bedroom");
  expect(lines()).toEqual([]);
  expect(canContinue()).toBe(true);

  type("Old phone 2");
  expect(canContinue()).toBe(false);
  expect(roomField().value).toBe("");
  choose(/Create new device/);
  expect(canContinue()).toBe(true);
  type("Old phone");
  choose(/^Old phone/);
  await press("Continue");
  expect(bodiesOf("signin.register")).toMatchObject([
    { name: "Old phone", room: "Bedroom", existing_device: "a" },
  ]);
  expect(onGranted).toHaveBeenCalledOnce();
});

test("a device that is online is asked about first", async () => {
  await openPane();
  type("iph");
  choose(/^iPhone/);
  expect(screen.getByText("Use iPhone here?")).toBeTruthy();
  expect(
    screen.getByText(
      "iPhone is online now. It is signed out there, and this device takes its place.",
    ),
  ).toBeTruthy();
  await press("Cancel");
  expect(nameField().value).toBe("iph");
  expect(roomField().value).toBe("");
  expect(canContinue()).toBe(false);

  fireEvent.click(nameField());
  choose(/^iPhone/);
  await press("Use it here");
  expect(nameField().value).toBe("iPhone");
  expect(roomField().value).toBe("Living room");
  expect(canContinue()).toBe(true);
});

test("a device that came online since is asked about at Continue", async () => {
  const { answers, bodiesOf, onGranted } = await openPane({
    "signin.register": ["signin.refused", { reason: "device_is_online" }],
  });
  type("old");
  choose(/^Old phone/);
  await press("Continue");
  expect(screen.getByText("Use Old phone here?")).toBeTruthy();
  expect(onGranted).not.toHaveBeenCalled();
  await press("Cancel");
  expect(nameField().value).toBe("old");
  expect(roomField().value).toBe("");
  expect(canContinue()).toBe(false);

  fireEvent.click(nameField());
  choose(/^Old phone/);
  await press("Continue");
  answers["signin.register"] = ["signin.granted", { credential: "c" }];
  await press("Use it here");
  const bodies = bodiesOf("signin.register");
  expect(bodies).toHaveLength(3);
  expect(bodies[1]).not.toHaveProperty("confirms_online_device");
  expect(bodies[2]).toMatchObject({
    name: "Old phone",
    room: "Bedroom",
    existing_device: "a",
    confirms_online_device: true,
  });
  expect(onGranted).toHaveBeenCalledOnce();
  // Sent: the fields wait for what comes next.
  expect(nameField().readOnly).toBe(true);
  expect(roomField().readOnly).toBe(true);
});

test("the lit line stays on its device when the list changes", () => {
  const onChoose = vi.fn();
  const field = (devices: ExistingDevice[]) => (
    <DeviceNameField
      devices={devices}
      value="phone"
      onValueChange={() => {}}
      choice={undefined}
      onChoose={onChoose}
    />
  );
  const litLine = () =>
    document.getElementById(
      nameField().getAttribute("aria-activedescendant") ?? "",
    )?.textContent;
  // Before the list: only the line for a new device.
  const { rerender } = render(field([]));
  fireEvent.focus(nameField());
  fireEvent.keyDown(nameField(), { key: "ArrowDown" });
  rerender(field(listed));
  expect(litLine()).toMatch(/^Create new device/);
  fireEvent.keyDown(nameField(), { key: "ArrowUp" });
  expect(litLine()).toMatch(/^iPhone/);

  const [oldPhone, iPhone] = listed as [ExistingDevice, ExistingDevice];
  rerender(field([iPhone, oldPhone]));
  expect(litLine()).toMatch(/^iPhone/);
  // A device that is gone leaves no line lit, and Enter takes none.
  rerender(field([oldPhone]));
  expect(litLine()).toBeUndefined();
  fireEvent.keyDown(nameField(), { key: "Enter" });
  expect(onChoose).not.toHaveBeenCalled();
});

test("a device that is gone by now is chosen again, from a new list", async () => {
  const { answers, bodiesOf } = await openPane({
    "signin.register": ["signin.refused", { reason: "device_not_available" }],
  });
  type("old");
  choose(/^Old phone/);
  answers["signin.devices_list"] = ["signin.devices", { devices: [] }];
  await press("Continue");
  expect(screen.getByRole("alert").textContent).toMatch(/Choose again/);
  expect(bodiesOf("signin.devices_list")).toHaveLength(2);
  expect(canContinue()).toBe(false);
  fireEvent.click(nameField());
  expect(lines()).toHaveLength(1);
});

const inBrowser = {
  registrationForm: () => "web_app" as const,
  browserKey: () => "key-of-this-browser",
};
/** What this browser was: its admin panel, and its web app. */
const ofThisBrowser = (connected: boolean): Record<string, Answer> => ({
  "signin.devices_list": [
    "signin.devices",
    {
      devices: [
        { ...device("p", "Chrome", undefined), form: "admin_panel" },
        { ...device("w", "iPad", "Kitchen", connected), form: "web_app" },
        ...listed,
      ].map((one) => ({
        ...one,
        is_this_browser: one.device === "p" || one.device === "w",
      })),
    },
  ],
});

test("a browser that was a device before has it chosen already", async () => {
  const { bodiesOf } = await openPane(ofThisBrowser(false), inBrowser);
  expect(nameField().value).toBe("iPad");
  expect(roomField().value).toBe("Kitchen");
  await press("Continue");
  const browser_key = "key-of-this-browser";
  // Read again at Continue.
  expect(bodiesOf("signin.devices_list")).toEqual([
    { browser_key },
    { browser_key },
  ]);
  expect(bodiesOf("signin.register")).toMatchObject([
    { name: "iPad", room: "Kitchen", existing_device: "w", browser_key },
  ]);
});

test("the device that was filled in can be changed, and is asked about when it is online", async () => {
  const { bodiesOf } = await openPane(
    {
      ...ofThisBrowser(true),
      "signin.register": ["signin.refused", { reason: "device_is_online" }],
    },
    inBrowser,
  );
  expect(screen.queryByText("Use iPad here?")).toBeNull();
  await press("Continue");
  expect(screen.getByText("Use iPad here?")).toBeTruthy();
  await press("Cancel");
  // It is not filled in a second time.
  expect(nameField().value).toBe("");
  expect(roomField().value).toBe("");
  type("Desk");
  choose(/Create new device/);
  await press("Continue");
  expect(bodiesOf("signin.register")[1]).not.toHaveProperty("existing_device");
});

test("a filled in device that another browser became since is not taken back", async () => {
  const { answers, bodiesOf } = await openPane(ofThisBrowser(false), inBrowser);
  // Nor without an answer. The choice stays then, to try again.
  answers["signin.devices_list"] = ["permission.denied", {}];
  await press("Continue");
  expect(screen.getByRole("alert").textContent).toMatch(/Try again/);
  expect(canContinue()).toBe(true);
  answers["signin.devices_list"] = ["signin.devices", { devices: listed }];
  await press("Continue");
  expect(screen.getByRole("alert").textContent).toMatch(/Choose again/);
  expect(bodiesOf("signin.register")).toEqual([]);
  expect(canContinue()).toBe(false);
});

test("Cancel gives the filled in device back", async () => {
  const web_app = { form: "web_app" as const, is_this_browser: true };
  const devices = [
    { ...device("w", "iPad", "Kitchen"), ...web_app },
    device("m", "iPad mini", "Hall", true),
  ];
  const { bodiesOf } = await openPane(
    { "signin.devices_list": ["signin.devices", { devices }] },
    inBrowser,
  );
  // The list under the name has both.
  fireEvent.click(nameField());
  choose(/^iPad mini/);
  await press("Cancel");
  expect(nameField().value).toBe("iPad");
  expect(roomField().value).toBe("Kitchen");
  await press("Continue");
  expect(bodiesOf("signin.register")).toMatchObject([{ existing_device: "w" }]);
});

test("nothing is filled in over what was typed before the list came", async () => {
  let arrive = () => {};
  const late = new Promise<void>((resolve) => {
    arrive = resolve;
  });
  const [answered, body] = ofThisBrowser(false)["signin.devices_list"] ?? [];
  const request = async (asked: string) => {
    if (asked !== "signin.devices_list") return { type: "error", body: {} };
    await late;
    return { type: answered, body };
  };
  render(
    <DevicePane
      bridge={{ request, on: () => () => {} } as unknown as Bridge}
      step={3}
      steps={4}
      walk={false}
      kind="personal"
      onGranted={() => {}}
    />,
    { wrapper: onDevice(inBrowser) },
  );
  type("De");
  await act(async () => arrive());
  expect(nameField().value).toBe("De");
  expect(canContinue()).toBe(false);
});

test("without a list a new device can still be made", async () => {
  const { bodiesOf } = await openPane({
    "signin.devices_list": ["permission.denied", {}],
  });
  type(" Desk ");
  choose(/Create new device/);
  await press("Continue");
  const [body] = bodiesOf("signin.register");
  expect(body).toMatchObject({ name: "Desk" });
  expect(body).not.toHaveProperty("existing_device");
  expect(body).not.toHaveProperty("room");
});

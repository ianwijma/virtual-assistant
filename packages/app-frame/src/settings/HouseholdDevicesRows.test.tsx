// @vitest-environment jsdom

import { act } from "react";
import { createRoot } from "react-dom/client";
import { beforeAll, expect, test } from "vitest";
import { HouseholdDevicesRows } from "./HouseholdDevicesRows";
import { deviceList, type SettingValue, switchesAgain } from "./store";

beforeAll(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
});

const devices = [
  { device_id: "hall", device_name: "Hall tablet" },
  { device_id: "kitchen", device_name: "Kitchen tablet" },
];

test("a switch allows one device, and one that is gone is never a change", async () => {
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  const changes: SettingValue[] = [];
  const saved = deviceList(["gone", "kitchen"]);
  const show = (value: SettingValue, notLoaded = false) =>
    act(async () =>
      root.render(
        <HouseholdDevicesRows
          known={{ devices: notLoaded ? [] : devices, notLoaded }}
          saved={saved}
          value={value}
          onChange={(next) => changes.push(next)}
        />,
      ),
    );
  const toggle = (name: string) =>
    act(async () =>
      page.querySelector<HTMLElement>(`[aria-label="${name}"]`)?.click(),
    );
  await show(saved);
  await toggle("Hall tablet");
  await toggle("Kitchen tablet");
  expect(changes).toEqual([deviceList(["hall", "kitchen"]), deviceList([])]);

  // Switched back: the saved value again, so nothing is left to save.
  await show(changes[0]);
  await toggle("Hall tablet");
  expect(changes[2]).toBe(saved);
  expect(page.textContent).toContain("Approvals never show there");

  await show(saved, true);
  expect(page.textContent).toContain("The devices could not be loaded");
  await act(async () => root.unmount());
});

test("only the switches somebody changed are set again", () => {
  // Hall on and study off, on a list where the kitchen went off and the attic on.
  expect(
    switchesAgain(
      deviceList(["kitchen", "study"]),
      deviceList(["hall", "kitchen"]),
      deviceList(["attic", "study"]),
    ),
  ).toEqual(deviceList(["attic", "hall"]));
});

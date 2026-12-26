// @vitest-environment jsdom

import { act } from "react";
import { createRoot } from "react-dom/client";
import { beforeAll, expect, test } from "vitest";
import { HouseholdDevicesRows } from "./HouseholdDevicesRows";
import { deviceList, type SettingValue } from "./store";

beforeAll(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
});

test("a switch allows one device, and one that is gone is not kept", async () => {
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  const changes: SettingValue[] = [];
  const value = deviceList(["gone", "kitchen"]);
  await act(async () =>
    root.render(
      <HouseholdDevicesRows
        devices={[
          { device_id: "hall", device_name: "Hall tablet" },
          { device_id: "kitchen", device_name: "Kitchen tablet" },
        ]}
        saved={value}
        value={value}
        onChange={(next) => changes.push(next)}
      />,
    ),
  );
  const toggle = (name: string) =>
    page.querySelector<HTMLElement>(`[aria-label="${name}"]`);
  await act(async () => toggle("Hall tablet")?.click());
  await act(async () => toggle("Kitchen tablet")?.click());
  expect(changes).toEqual([deviceList(["hall", "kitchen"]), deviceList([])]);
  expect(page.textContent).toContain("Never shown there: approvals");
  await act(async () => root.unmount());
});

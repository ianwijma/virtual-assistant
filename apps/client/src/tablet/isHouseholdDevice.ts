import type { DeviceForm } from "@heem/bridge";

/**
 * A household device: a tablet or a phone the server said is the household's.
 * A desktop is not one yet (decision 2180).
 */
export function isHouseholdDevice(
  form: DeviceForm,
  household: boolean | undefined,
): boolean {
  return form !== "desktop" && household === true;
}

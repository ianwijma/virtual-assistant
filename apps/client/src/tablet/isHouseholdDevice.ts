import type { DeviceForm } from "@heem/bridge";

/**
 * A household device: a tablet or a phone signed in with no person (household
 * devices have none). A desktop is not one yet (decision 2180).
 */
export function isHouseholdDevice(
  form: DeviceForm,
  personId: string | undefined,
): boolean {
  return form !== "desktop" && personId === undefined;
}

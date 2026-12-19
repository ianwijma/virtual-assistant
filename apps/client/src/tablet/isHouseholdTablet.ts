import type { DeviceForm } from "@heem/bridge";

/** A household tablet: a tablet signed in with no person (household devices have none). */
export function isHouseholdTablet(
  form: DeviceForm,
  personId: string | undefined,
): boolean {
  return form === "tablet" && personId === undefined;
}

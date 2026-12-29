import type { Welcome } from "@heem/bridge";

/**
 * Whether home says with this welcome that it does not know this device: a
 * whole welcome that names none. A broken one says nothing.
 */
export function rejectsDevice(welcome: Welcome): boolean {
  return (
    typeof welcome.server_version === "string" &&
    typeof welcome.household_name === "string" &&
    typeof welcome.version?.major === "number" &&
    (welcome.device === undefined || welcome.device === null)
  );
}

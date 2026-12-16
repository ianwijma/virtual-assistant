import type { ClipboardSendTarget } from "@heem/bridge";
import { Select } from "@heem/ui";

/** The value of "This device": it sends no `ring_on`. */
export const thisDevice = "";

export type RingsOnSelectProps = {
  /** The person's other devices. */
  devices: readonly ClipboardSendTarget[];
  /** The chosen device id, or `thisDevice`. */
  value: string;
  onValueChange: (value: string) => void;
};

/** The select "Rings on": this device first, then the other devices. "Everywhere" is not a choice. */
export function RingsOnSelect({
  devices,
  value,
  onValueChange,
}: RingsOnSelectProps) {
  return (
    <Select
      label="Rings on"
      value={value}
      onValueChange={onValueChange}
      options={[
        { value: thisDevice, label: "This device" },
        ...devices.map((device) => ({
          value: device.device_id,
          label: device.device_name,
        })),
      ]}
    />
  );
}

/** The `ring_on` a select value stands for: none for this device. */
export function ringOnOf(value: string): string | undefined {
  return value === thisDevice ? undefined : value;
}

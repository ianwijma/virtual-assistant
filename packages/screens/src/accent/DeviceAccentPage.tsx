import { type AccentChoice, AccentPicker, type DeviceKind } from "@heem/ui";

export type DeviceAccentPageProps = {
  /** The kind of device the page runs on: the one the preview draws. */
  device: Exclude<DeviceKind, "admin">;
  /** The accent set for this device. Undefined: it follows the household. */
  accentName: string | undefined;
  householdAccentName: string;
  /**
   * What the device shows while it follows the household: the signed-in
   * person's accent when they have one (decision 2101). The preview draws it.
   */
  accentWhenFollowing: AccentChoice;
  /** The choice differs from what is saved. */
  changed: boolean;
  /** Undefined means "Follow the household". */
  onAccentNameChange: (next: string | undefined) => void;
};

const previewTitles = {
  phone: "This phone",
  tablet: "This tablet",
  desktop: "This desktop",
};

/**
 * The accent of this device. The host draws the title and the way back, and
 * owns the draft and the Save bar.
 */
export function DeviceAccentPage({
  device,
  accentName,
  householdAccentName,
  accentWhenFollowing,
  changed,
  onAccentNameChange,
}: DeviceAccentPageProps) {
  return (
    <AccentPicker
      label="Accent"
      builtInOnly
      value={{ kind: "accent", accent: accentName ?? householdAccentName }}
      // A touch while following reports "Its own" first and the touched
      // accent after it, so the touched one is what stays.
      onValueChange={(next) => {
        if (next.kind === "accent") onAccentNameChange(next.accent);
      }}
      household={{ kind: "accent", accent: householdAccentName }}
      previewWhenFollowing={accentWhenFollowing}
      following={accentName === undefined}
      onFollowingChange={(following) =>
        onAccentNameChange(following ? undefined : householdAccentName)
      }
      ownDescription="Set for this device"
      changed={changed}
      previewDevices={[device]}
      previewLabel="Preview, on this device only"
      previewTitle={previewTitles[device]}
    />
  );
}

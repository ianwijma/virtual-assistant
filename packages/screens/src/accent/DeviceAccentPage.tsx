import type { DeviceKind } from "@heem/ui";
import { AccentChooser } from "./AccentChooser";
import type { StoredAccent } from "./storedAccent";

export type DeviceAccentPageProps = {
  /** The kind of device the page runs on: the one the preview draws. */
  device: Exclude<DeviceKind, "admin">;
  /** The accent set for this device. Undefined: it follows the household. */
  accent: StoredAccent | undefined;
  householdAccent: StoredAccent;
  /**
   * What the device shows while it follows the household: the signed-in
   * person's accent when they have one (decision 2101). The preview draws it.
   */
  accentWhenFollowing: StoredAccent;
  /** The choice differs from what is saved. */
  changed: boolean;
  /** Undefined means "Follow the household". */
  onAccentChange: (next: StoredAccent | undefined) => void;
  /** The preview's title, in place of the one for `device`. */
  previewTitle?: string;
};

const previewTitles = {
  phone: "This phone",
  tablet: "This tablet",
  desktop: "This desktop",
};

/**
 * The accent of this device. The host draws the title and the way back, and
 * owns the draft and the Save bar; it remounts the page with a `key` on Discard.
 */
export function DeviceAccentPage({
  device,
  accent,
  householdAccent,
  accentWhenFollowing,
  changed,
  onAccentChange,
  previewTitle,
}: DeviceAccentPageProps) {
  return (
    <AccentChooser
      label="Accent"
      value={accent ?? householdAccent}
      // A touch while following reports "Its own" first and the touched
      // accent after it, so the touched one is what stays.
      onValueChange={onAccentChange}
      household={householdAccent}
      previewWhenFollowing={accentWhenFollowing}
      following={accent === undefined}
      onFollowingChange={(following) =>
        onAccentChange(following ? undefined : householdAccent)
      }
      ownDescription="Set for this device"
      changed={changed}
      previewDevices={[device]}
      previewLabel="Preview, on this device only"
      previewTitle={previewTitle ?? previewTitles[device]}
    />
  );
}

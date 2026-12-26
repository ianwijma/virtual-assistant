import { DeviceAccentPage, type DeviceAccentPageProps } from "@heem/screens";
import type { FollowedAccent } from "../accent/useShownAccent";
import { followHousehold, type SettingValue } from "./store";

/** The accent's page on the value of a settings draft. */
export function DraftAccentPage({
  device,
  followed,
  value,
  changed,
  onChange,
  previewTitle,
}: {
  previewTitle?: string;
  device: DeviceAccentPageProps["device"];
  followed: FollowedAccent;
  value: SettingValue;
  changed: boolean;
  onChange: (next: SettingValue) => void;
}) {
  return (
    <DeviceAccentPage
      device={device}
      previewTitle={previewTitle}
      accent={
        value === followHousehold
          ? undefined
          : typeof value === "object" && value.kind === "own_accent"
            ? { name: "own", colours: value.colours }
            : { name: String(value) }
      }
      householdAccent={followed.householdAccent}
      accentWhenFollowing={followed.accentWhenFollowing}
      changed={changed}
      onAccentChange={(next) =>
        onChange(
          !next
            ? followHousehold
            : next.name === "own" && next.colours
              ? { kind: "own_accent", colours: next.colours }
              : next.name,
        )
      }
    />
  );
}

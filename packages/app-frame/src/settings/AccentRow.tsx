import { accentName, Dot, Row, RowValue } from "@heem/ui";
import type { FollowedAccent } from "../accent/useShownAccent";
import { describeValue } from "./SettingNotices";
import {
  followHousehold,
  type SettingValue,
  settingDefinitions,
} from "./store";

/** The row "Accent" with what is set, which opens the accent's page. */
export function AccentRow({
  value,
  householdAccent,
  changed,
  onClick,
}: {
  value: SettingValue;
  householdAccent: FollowedAccent["householdAccent"];
  changed: boolean;
  onClick: () => void;
}) {
  const definition = settingDefinitions.find((d) => d.setting_key === "accent");
  if (!definition) return null;
  return (
    <Row
      title={
        <span className="flex items-center gap-2">
          {definition.label}
          {changed ? <Dot kind="accent" label="Changed" /> : null}
        </span>
      }
      onClick={onClick}
      end={
        <RowValue>
          {value === followHousehold
            ? `Follows the household (${
                householdAccent.name === "own"
                  ? "Own colours"
                  : accentName(householdAccent.name)
              })`
            : describeValue(definition, value)}
        </RowValue>
      }
    />
  );
}

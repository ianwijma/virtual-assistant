import { Segmented, Select, SettingsField, SettingsLine } from "@heem/ui";
import { hourOptionsWith } from "../pages/features/WeekWindows";
import { minuteOfTime, timeOfMinute } from "../pages/features/weekSchedule";

/** The digest email of one person, by the names of its settings. */
export type DigestChoice = {
  digest_frequency: "off" | "hourly" | "daily";
  /** A minute of the day at home. */
  digest_daily_minute: number;
};

/** What the server does while nothing is set. */
export const DIGEST_DEFAULTS: DigestChoice = {
  digest_frequency: "off",
  digest_daily_minute: 480,
};

export const DIGEST_SENTENCE =
  "Shared lists that changed, new emails and missed notifications, in one email. Nothing new: no email.";

const FREQUENCIES = [
  { value: "off", label: "Off" },
  { value: "hourly", label: "Every hour" },
  { value: "daily", label: "Every day" },
];

/** How often the digest comes, and at what time the daily one does. */
export function DigestFields(props: {
  choice: DigestChoice;
  onChange: (change: Partial<DigestChoice>) => void;
  isChanged?: (field: keyof DigestChoice) => boolean;
  disabled?: boolean;
}) {
  const { choice, onChange, isChanged, disabled } = props;
  const time = timeOfMinute(choice.digest_daily_minute);
  return (
    <SettingsLine>
      <SettingsField
        label="Send it"
        changed={isChanged?.("digest_frequency") ?? false}
      >
        <div>
          <Segmented
            aria-label="Send the digest email"
            options={FREQUENCIES}
            disabled={disabled}
            value={choice.digest_frequency}
            onValueChange={(value) =>
              onChange({
                digest_frequency: value as DigestChoice["digest_frequency"],
              })
            }
          />
        </div>
        {choice.digest_frequency === "hourly" ? (
          <span className="type-label text-text-2">
            Not at night: the first one in the morning holds all of it.
          </span>
        ) : null}
      </SettingsField>
      {choice.digest_frequency === "daily" ? (
        <Select
          label="At"
          disabled={disabled}
          changed={isChanged?.("digest_daily_minute")}
          options={hourOptionsWith(time)}
          value={time}
          onValueChange={(value) =>
            onChange({ digest_daily_minute: minuteOfTime(value) })
          }
        />
      ) : null}
    </SettingsLine>
  );
}

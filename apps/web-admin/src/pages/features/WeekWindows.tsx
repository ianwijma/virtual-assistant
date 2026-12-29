import type { Weekday } from "@heem/bridge";
import { ChoiceChip, Select, SettingsField, Toggle } from "@heem/ui";
import {
  coveredParts,
  DAY_MINUTES,
  inWeekOrder,
  minuteOfTime,
  timeOfMinute,
  WEEK,
  type WeekWindow,
} from "./weekSchedule";

const HALF_HOURS = Array.from({ length: 48 }, (_, half) => {
  const value = timeOfMinute(half * 30);
  return { value, label: value };
});

/** The half-hour options, plus the stored time when it is between them. */
export function hourOptionsWith(time: string) {
  return HALF_HOURS.some((option) => option.value === time)
    ? HALF_HOURS
    : [...HALF_HOURS, { value: time, label: time }].sort((first, second) =>
        first.value.localeCompare(second.value),
      );
}

const percent = (minutes: number) => `${(minutes / DAY_MINUTES) * 100}%`;

/** The week as seven bars of 24 hours, filled where a window holds. */
export function WeekPicture({ windows }: { windows: readonly WeekWindow[] }) {
  return (
    <div aria-hidden="true" className="flex flex-col gap-1">
      {WEEK.map(({ day, name }) => (
        <div key={day} className="flex items-center gap-2">
          <span className="w-8 flex-none type-label text-text-2">
            {name.slice(0, 3)}
          </span>
          <span className="relative h-3 min-w-0 flex-1 overflow-hidden rounded-full bg-control">
            {coveredParts(windows, day).map((part) => (
              <span
                key={part.from}
                className="absolute inset-y-[0px] bg-accent"
                style={{
                  left: percent(part.from),
                  width: percent(part.to - part.from),
                }}
              />
            ))}
          </span>
        </div>
      ))}
      <div className="flex items-center gap-2 type-caption text-text-2">
        <span className="w-8 flex-none" />
        <span className="flex min-w-0 flex-1 justify-between">
          {["00", "06", "12", "18", "24"].map((hour) => (
            <span key={hour}>{hour}</span>
          ))}
        </span>
      </div>
    </div>
  );
}

/** Seven day chips. */
function DayChips({
  weekdays,
  onChange,
}: {
  weekdays: readonly Weekday[];
  onChange: (weekdays: Weekday[]) => void;
}) {
  return (
    <fieldset
      aria-label="Days"
      className="m-[0] flex min-w-[0] gap-1 border-0 p-[0]"
    >
      {WEEK.map(({ day, letter, name }) => (
        <ChoiceChip
          key={day}
          aria-label={name}
          chosen={weekdays.includes(day)}
          className="size-control-sm flex-none! justify-center px-[0]!"
          onClick={() =>
            onChange(
              weekdays.includes(day)
                ? weekdays.filter((one) => one !== day)
                : inWeekOrder([...weekdays, day]),
            )
          }
        >
          {letter}
        </ChoiceChip>
      ))}
    </fieldset>
  );
}

/** The fields of one window: its days, All day, and From and To. */
export function WindowFields({
  window,
  usual,
  onChange,
}: {
  window: WeekWindow;
  /** The hours it gets when All day is switched off. */
  usual: Pick<WeekWindow, "startMinute" | "endMinute">;
  onChange: (window: WeekWindow) => void;
}) {
  const allDay = window.startMinute === 0 && window.endMinute === 0;
  const from = timeOfMinute(window.startMinute);
  const to = timeOfMinute(window.endMinute);
  return (
    <>
      <SettingsField label="Days">
        <DayChips
          weekdays={window.weekdays}
          onChange={(weekdays) => onChange({ ...window, weekdays })}
        />
      </SettingsField>
      <div className="flex items-center justify-between type-body">
        All day
        <Toggle
          aria-label="All day"
          checked={allDay}
          onCheckedChange={(on) =>
            onChange({
              ...window,
              ...(on ? { startMinute: 0, endMinute: 0 } : usual),
            })
          }
        />
      </div>
      {allDay ? null : (
        <div className="grid grid-cols-2 gap-3">
          <Select
            label="From"
            options={hourOptionsWith(from)}
            value={from}
            onValueChange={(time) =>
              onChange({ ...window, startMinute: minuteOfTime(time) })
            }
          />
          <Select
            label="To"
            hint={
              window.endMinute <= window.startMinute
                ? "The next day"
                : undefined
            }
            options={hourOptionsWith(to)}
            value={to}
            onValueChange={(time) =>
              onChange({ ...window, endMinute: minuteOfTime(time) })
            }
          />
        </div>
      )}
    </>
  );
}

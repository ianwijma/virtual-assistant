import { ListChecks, SlidersHorizontal, Timer } from "@heem/assets/icons";
import type { DeviceRefusedChange } from "@heem/bridge";
import { Icon, RefusedChange } from "@heem/ui";
import { refusedWords, type SettingWords } from "./refusedWords";

const icons = {
  list: ListChecks,
  list_item: ListChecks,
  timer: Timer,
  setting: SlidersHorizontal,
} as const;

/** "now" under a minute, then "2 m", "3 h", "4 d". */
function ago(at: number, now: number): string {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} m`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h` : `${Math.floor(hours / 24)} d`;
}

export type RefusedChangeCardProps = {
  change: DeviceRefusedChange;
  /** The signed-in person: their own other device changed it first. */
  personId: string;
  /** The name of a person of the household, when known. */
  nameOf: (personId: string) => string | undefined;
  settingWords?: SettingWords;
  now: number;
  plain?: boolean;
  /** Keep what stands, or dismiss the card. */
  onKeep: () => void;
  onUseMine: () => void;
};

/** A change of this device the server refused, for the person to choose. */
export function RefusedChangeCard({
  change,
  personId,
  nameOf,
  settingWords,
  now,
  plain,
  onKeep,
  onUseMine,
}: RefusedChangeCardProps) {
  const { recordName, yours, stands, reason } = refusedWords(
    change,
    now,
    settingWords,
  );
  const shared = {
    icon: <Icon icon={icons[change.record_kind]} />,
    recordName,
    time: ago(change.refused_at, now),
    yours,
    plain,
  };
  if (stands === undefined) {
    return <RefusedChange {...shared} reason={reason} onDismiss={onKeep} />;
  }
  const first = change.changed_first_by;
  // Nobody made the change that stands, such as a timer that rang.
  let person: string | undefined;
  if (first !== undefined) {
    person =
      first === personId ? "another device" : (nameOf(first) ?? "someone else");
  }
  return (
    <RefusedChange
      {...shared}
      person={person}
      stands={stands}
      onKeep={onKeep}
      onUseMine={onUseMine}
    />
  );
}

import { CallPersonChip } from "@heem/ui";
import type { SpeakerChipState } from "./useSpeakerChip";

/**
 * The chip beside the assistant's name: the recognised person, whose touch
 * opens the one item that reports a wrong match, or the Guest chip, which
 * is only a label.
 */
export function TabletSpeakerChip({
  chip,
  onWrongMatch,
}: {
  chip: SpeakerChipState;
  onWrongMatch: () => void;
}) {
  if (chip.kind === "guest") return <CallPersonChip guest />;
  return (
    <CallPersonChip
      menuAt="start"
      person={{
        name: chip.name,
        initial: chip.name.trim().slice(0, 1).toUpperCase(),
        photo: chip.photo,
        accent:
          typeof chip.accent === "string" ? `accent-${chip.accent}` : undefined,
      }}
      onNotPerson={onWrongMatch}
    />
  );
}

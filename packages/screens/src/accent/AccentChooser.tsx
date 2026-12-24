import {
  AccentPicker,
  type AccentPickerProps,
  ColourWheel,
  readyPairs,
} from "@heem/ui";
import { useState } from "react";
import {
  choiceOf,
  cssOf,
  huesOf,
  isReadableAccent,
  isSameAccent,
  type OwnColours,
  ownColoursAfter,
  readyPairOf,
  type StoredAccent,
  storedOf,
} from "./storedAccent";

export type AccentChooserProps = Pick<
  AccentPickerProps,
  | "label"
  | "changed"
  | "ownDescription"
  | "previewDevices"
  | "previewLabel"
  | "previewTitle"
  | "following"
  | "onFollowingChange"
> & {
  value: StoredAccent;
  /** While following, `onFollowingChange(false)` comes first. */
  onValueChange: (next: StoredAccent) => void;
  /** Given for a device and a person, which can follow it. */
  household?: StoredAccent;
  /** What the preview draws while following. The household's accent by default. */
  previewWhenFollowing?: StoredAccent;
  /** Text stays readable. By default this is worked out for what is previewed. */
  readable?: boolean;
};

// The colours of an accent of one's own, not of a ready pair.
function ownColoursOf({ name, colours }: StoredAccent) {
  return name === "own" && colours && !readyPairOf(colours)
    ? colours
    : undefined;
}

const isSameColours = (a: OwnColours, b: OwnColours) =>
  isSameAccent({ name: "own", colours: a }, { name: "own", colours: b });

function shuffled<T>(entries: T[]): T[] {
  const copy = [...entries];
  for (let at = copy.length - 1; at > 0; at--) {
    const other = Math.floor(Math.random() * (at + 1));
    [copy[at], copy[other]] = [copy[other], copy[at]];
  }
  return copy;
}

/**
 * The accent picker with its pairs and the colour wheel. The host owns the
 * draft and remounts it with a `key` on Discard.
 */
export function AccentChooser({
  value,
  onValueChange,
  household,
  previewWhenFollowing,
  following = false,
  onFollowingChange,
  readable = isReadableAccent(
    (following && (previewWhenFollowing ?? household)) || value,
  ),
  ...pickerProps
}: AccentChooserProps) {
  const [pairs, setPairs] = useState(readyPairs);
  // While following, the value is the household's and not one's own.
  const valueOwn = following ? undefined : ownColoursOf(value);
  // The last own colours stay as a swatch when something else is chosen.
  const [lastOwn, setLastOwn] = useState<OwnColours | undefined>(valueOwn);
  const ownColours = valueOwn ?? lastOwn;
  const keepOwn = () => {
    if (valueOwn) setLastOwn(valueOwn);
  };
  const [wheelOpen, setWheelOpen] = useState(false);
  // Where the handles were put, and the colours that made. Other colours, such
  // as those a device takes over from the household, bring their own hues.
  const [lastMove, setLastMove] = useState<{
    hues: [number, number];
    colours: OwnColours;
  }>();
  const hues =
    lastMove && ownColours && isSameColours(lastMove.colours, ownColours)
      ? lastMove.hues
      : huesOf(ownColours);

  // The wheel makes the colours and chooses them.
  const makeOwn = (next: [number, number]) => {
    const colours = ownColoursAfter(ownColours, hues, next);
    setLastMove({ hues: next, colours });
    setLastOwn(colours);
    if (following) onFollowingChange?.(false);
    onValueChange({ name: "own", colours });
  };

  return (
    <>
      <AccentPicker
        {...pickerProps}
        value={choiceOf(value)}
        onValueChange={(choice) => {
          keepOwn();
          onValueChange(storedOf(choice, ownColours));
        }}
        household={household && choiceOf(household)}
        previewWhenFollowing={
          previewWhenFollowing && choiceOf(previewWhenFollowing)
        }
        following={following}
        onFollowingChange={(next) => {
          keepOwn();
          onFollowingChange?.(next);
        }}
        readable={readable}
        pairs={pairs}
        ownColors={ownColours ? cssOf(ownColours) : undefined}
        onShuffle={() => setPairs(shuffled(readyPairs))}
        onMakeOwn={() => {
          setWheelOpen(true);
          if (!ownColours) makeOwn(hues);
        }}
      />
      {wheelOpen ? (
        <ColourWheel
          mainHue={hues[0]}
          onMainHueChange={(hue) => makeOwn([hue, hues[1]])}
          secondHue={hues[1]}
          onSecondHueChange={(hue) => makeOwn([hues[0], hue])}
          hint
        />
      ) : null}
    </>
  );
}

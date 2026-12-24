import { CaretRight, Shuffle, Warning } from "@heem/assets/icons";
import { useId } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Label, NoteOk } from "../../../core/label/Label";
import { Link } from "../../../core/link/Link";
import { Choice, RadioGroup } from "../../../core/radio/Radio";
import { cx } from "../../../core/shared/hooks";
import { Swatch, SwatchPairs, SwatchRow } from "../../../core/swatch/Swatch";
import {
  type DeviceKind,
  DevicePreview,
  type DevicePreviewFallback,
  DevicePreviewOne,
} from "../device-preview/DevicePreview";
import {
  type AccentColours,
  accentName,
  builtInAccents,
  isSamePair,
  readyPairs,
} from "./accent-picker";

/** What is chosen: a built-in accent, a ready pair, or an accent of one's own. */
export type AccentChoice =
  | { kind: "accent"; accent: string }
  | { kind: "pair"; colors: AccentColours }
  | { kind: "own"; colors: AccentColours };

export type AccentPickerProps = {
  /** What the setting is called: "Accent", "Household accent". */
  label: string;
  /** What is chosen. */
  value: AccentChoice;
  onValueChange?: (value: AccentChoice) => void;
  /** The pairs that go together. The picker's own list by default. */
  pairs?: AccentColours[];
  /** The accent of one's own, once made: one more swatch at the end of the row. */
  ownColors?: AccentColours;
  /** Brings a new set of pairs. */
  onShuffle?: () => void;
  /** Opens the colour wheel. The link says "Change your own" when `ownColors` is set. */
  onMakeOwn?: () => void;
  /**
   * The household's accent: built in, or a pair or colours of its own. A
   * device or a person can follow it: the choice "Follow the household"
   * shows above the swatches.
   */
  household?: AccentChoice;
  /**
   * What the preview draws while following. The household's accent by default;
   * a device whose person has an accent of their own shows that one.
   */
  previewWhenFollowing?: AccentChoice;
  /** Follow the household is chosen. The swatches show its accent, dimmed. */
  following?: boolean;
  onFollowingChange?: (following: boolean) => void;
  /** The second line of "Its own": "Set for this device". */
  ownDescription?: string;
  /** Text stays readable in the chosen colours. */
  readable?: boolean;
  /** The setting differs from what is saved: a dot after the label. */
  changed?: boolean;
  /** The preview's caption, such as "Preview" or "Preview, on all four devices". */
  previewLabel?: string;
  /** One device is drawn with words beside it; several, in a row. */
  previewDevices?: DeviceKind[];
  /** The bold words beside a single drawing: "This phone". */
  previewTitle?: string;
  /** What the swatches are cut out of: a plain surface (the default) or glass. */
  ground?: "glass" | "plain";
  /** Where glass cannot be blurred, the preview's drawings take this ground. */
  previewFallback?: DevicePreviewFallback;
  className?: string;
};

const previewWords = "A quick preview. The change is kept when you save.";

// The colours the preview draws an accent in.
function previewColours(shown: AccentChoice) {
  return shown.kind === "accent"
    ? { accent: shown.accent }
    : { colors: shown.colors };
}

export type AccentPickerActionsProps = {
  /** An accent of one's own is set: the link says "Change your own". */
  own?: boolean;
  onShuffle?: () => void;
  onMakeOwn?: () => void;
  className?: string;
};

/** Shuffle, and the link to the colour wheel, on one line. */
export function AccentPickerActions({
  own = false,
  onShuffle,
  onMakeOwn,
  className,
}: AccentPickerActionsProps) {
  return (
    <div
      className={cx(
        "flex flex-wrap items-center justify-between gap-x-4 gap-y-2",
        className,
      )}
    >
      <Button size="small" icon={<Shuffle />} onClick={onShuffle}>
        Shuffle
      </Button>
      <Link
        className="inline-flex items-center gap-1 [&>svg]:size-icon-sm!"
        onClick={onMakeOwn}
      >
        {own ? "Change your own" : "Make your own"}
        <CaretRight />
      </Link>
    </div>
  );
}

/** Chooses the accent of the household, of a device or of a person. */
export function AccentPicker({
  label,
  value,
  onValueChange,
  pairs = readyPairs,
  ownColors,
  onShuffle,
  onMakeOwn,
  household,
  previewWhenFollowing,
  following = false,
  onFollowingChange,
  ownDescription = "Set for this device",
  readable = true,
  changed = false,
  previewLabel = "Preview",
  previewDevices = ["phone"],
  previewTitle = "This phone",
  ground = "plain",
  previewFallback,
  className,
}: AccentPickerProps) {
  const labelId = useId();
  const dimmed = following && household !== undefined;
  const shown: AccentChoice = dimmed ? household : value;
  const previewed = previewColours(
    dimmed ? (previewWhenFollowing ?? household) : value,
  );
  // Touching a swatch while following chooses "Its own".
  const choose = (next: AccentChoice) => {
    if (dimmed) onFollowingChange?.(false);
    onValueChange?.(next);
  };
  const single = previewDevices.length === 1 ? previewDevices[0] : undefined;
  return (
    // The picker is the query container: the preview goes beside it from 620 wide.
    <div className={cx("@container w-full min-w-[0]", className)}>
      <div className="flex min-w-[0] flex-col gap-4 @min-[620px]:flex-row @min-[620px]:items-start @min-[620px]:gap-8">
        <div className="flex min-w-[0] flex-1 flex-col gap-3 @min-[620px]:max-w-[440px]">
          <Label kind="field" id={labelId}>
            {label}
            {changed ? <Dot kind="accent" pop label="changed" /> : null}
          </Label>
          {household !== undefined ? (
            <RadioGroup
              aria-labelledby={labelId}
              value={following ? "household" : "own"}
              onValueChange={(next) =>
                onFollowingChange?.(next === "household")
              }
            >
              <Choice
                value="household"
                title="Follow the household"
                description={
                  <span className="flex items-center gap-2">
                    {household.kind === "accent" ? (
                      <Swatch size="dot" accent={household.accent} />
                    ) : (
                      <Swatch size="dot" colors={household.colors} />
                    )}
                    {household.kind === "accent"
                      ? accentName(household.accent)
                      : "Own colours"}
                  </span>
                }
              />
              <Choice
                value="own"
                title="Its own"
                description={ownDescription}
              />
            </RadioGroup>
          ) : null}
          <div
            className={cx("flex min-w-[0] flex-col", dimmed && "opacity-50")}
          >
            <Label kind="section" className="px-[0]!">
              Built in
            </Label>
            <SwatchRow
              aria-label="Built in"
              className="grid! grid-cols-[repeat(auto-fill,minmax(64px,1fr))] justify-items-center gap-x-2! gap-y-3! px-[0]!"
            >
              {builtInAccents.map((accent) => (
                <Swatch
                  key={accent}
                  accent={accent}
                  ground={ground}
                  label={accentName(accent)}
                  chosen={shown.kind === "accent" && shown.accent === accent}
                  onClick={() => choose({ kind: "accent", accent })}
                />
              ))}
              {ownColors ? (
                <Swatch
                  colors={ownColors}
                  ground={ground}
                  label="Your own"
                  // The household's own colours are not these.
                  chosen={
                    shown.kind === "own" && isSamePair(shown.colors, ownColors)
                  }
                  onClick={() => choose({ kind: "own", colors: ownColors })}
                />
              ) : null}
            </SwatchRow>
          </div>
          <div
            className={cx("flex min-w-[0] flex-col", dimmed && "opacity-50")}
          >
            <Label kind="section" className="px-[0]!">
              Pairs that go together
            </Label>
            <SwatchPairs
              aria-label="Pairs that go together"
              className="px-[0]!"
            >
              {pairs.map((pair) => (
                <Swatch
                  key={pair.join("-")}
                  colors={pair}
                  size="pair"
                  ground={ground}
                  aria-label={`${pair[0]} and ${pair[1]}`}
                  chosen={
                    shown.kind === "pair" && isSamePair(shown.colors, pair)
                  }
                  onClick={() => choose({ kind: "pair", colors: pair })}
                />
              ))}
            </SwatchPairs>
          </div>
          <AccentPickerActions
            own={ownColors !== undefined}
            onShuffle={onShuffle}
            onMakeOwn={onMakeOwn}
          />
          {/* Both lines share one grid cell: the slot keeps the taller height
              whichever shows, so the column does not shift the page when the
              state changes during a drag. The other line is hidden, not removed. */}
          <div className="grid min-w-[0]">
            <NoteOk
              className={cx(
                "col-start-1 row-start-1",
                !readable && "invisible",
              )}
              aria-hidden={!readable || undefined}
            >
              Checked: text stays readable
            </NoteOk>
            {/* A warning only: the colours can be kept. The word and the mark carry it. */}
            <p
              role="status"
              aria-hidden={readable || undefined}
              className={cx(
                "col-start-1 row-start-1 m-[0] flex items-start gap-2 type-label text-text [font-weight:600]!",
                readable && "invisible",
              )}
            >
              <Warning className="mt-[1px] size-icon-sm flex-none text-warning" />
              <span>
                Text may be hard to read in these colours. You can keep them.
              </span>
            </p>
          </div>
        </div>
        <div className="flex min-w-[0] flex-col gap-2 @min-[620px]:flex-none">
          <span className="type-label text-text-2">{previewLabel}</span>
          {single ? (
            <DevicePreviewOne
              device={single}
              title={previewTitle}
              fallback={previewFallback}
              {...previewed}
            >
              {previewWords}
            </DevicePreviewOne>
          ) : (
            <>
              <DevicePreview
                devices={previewDevices}
                fallback={previewFallback}
                {...previewed}
              />
              <span className="type-caption tracking-[0]! text-text-2">
                {previewWords}
              </span>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

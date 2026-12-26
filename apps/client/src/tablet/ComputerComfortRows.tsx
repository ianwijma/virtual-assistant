import { SettingsField, Slider } from "@heem/ui";
import { useId } from "react";
import {
  type ComputerComfortApi,
  tauriComputerComfort,
  useComputerComfort,
} from "./computerComfort";

/** One slider. Without a value it is off, and a line says why once that is known. */
function ComfortSlider({
  label,
  percent,
  offReason,
  onHold,
  onPercentChange,
}: {
  label: string;
  percent: number | null;
  offReason?: string;
  /** Somebody takes hold of the slider, by pointer or by key. */
  onHold?: () => void;
  onPercentChange: (percent: number) => void;
}) {
  const reasonId = useId();
  const off = percent === null;
  const reason = off ? offReason : undefined;
  return (
    <SettingsField label={label}>
      <Slider
        aria-label={label}
        aria-describedby={reason ? reasonId : undefined}
        value={percent ?? 0}
        disabled={off}
        showValue={!off}
        onPointerDown={onHold}
        onKeyDown={onHold}
        onValueChange={onPercentChange}
      />
      {reason ? (
        <span id={reasonId} className="type-label text-text-2">
          {reason}
        </span>
      ) : null}
    </SettingsField>
  );
}

/**
 * Volume and Brightness of a household computer. They are the computer's own:
 * nothing of them is kept in Heem. Where Heem cannot set them on this system,
 * there are no rows. Until that is known both are there and off, so that the
 * page does not move.
 */
export function ComputerComfortRows({
  api = tauriComputerComfort,
}: {
  api?: ComputerComfortApi;
}) {
  const { comfort, holdVolume, chooseVolume, chooseBrightness } =
    useComputerComfort(api);
  if (comfort === null) return null;
  return (
    <>
      <ComfortSlider
        label="Volume"
        percent={comfort?.volume_percent ?? null}
        offReason={comfort && "Heem finds no sound output on this computer."}
        onHold={holdVolume}
        onPercentChange={chooseVolume}
      />
      <ComfortSlider
        label="Brightness"
        percent={comfort?.brightness_percent ?? null}
        offReason={
          comfort &&
          (comfort.on_separate_monitor
            ? "Heem cannot set this screen. Use the buttons on the screen."
            : "Heem cannot set the brightness of this screen.")
        }
        onPercentChange={chooseBrightness}
      />
    </>
  );
}

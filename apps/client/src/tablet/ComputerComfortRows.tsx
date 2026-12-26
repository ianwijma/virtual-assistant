import { SettingsField, Slider } from "@heem/ui";
import { useId } from "react";
import {
  type ComputerComfortApi,
  tauriComputerComfort,
  useComputerComfort,
} from "./computerComfort";

/** One slider. Without a value it is off, and a line says why. */
function ComfortSlider({
  label,
  percent,
  offReason,
  onPercentChange,
}: {
  label: string;
  percent: number | null;
  offReason: string;
  onPercentChange: (percent: number) => void;
}) {
  const reasonId = useId();
  const off = percent === null;
  return (
    <SettingsField label={label}>
      <Slider
        aria-label={label}
        aria-describedby={off ? reasonId : undefined}
        value={percent ?? 0}
        disabled={off}
        showValue={!off}
        onValueChange={onPercentChange}
      />
      {off ? (
        <span id={reasonId} className="type-label text-text-2">
          {offReason}
        </span>
      ) : null}
    </SettingsField>
  );
}

/**
 * Volume and Brightness of a household computer. They are the computer's own:
 * nothing of them is kept in Heem. Where Heem cannot set them on this system,
 * there are no rows.
 */
export function ComputerComfortRows({
  api = tauriComputerComfort,
}: {
  api?: ComputerComfortApi;
}) {
  const [comfort, choose] = useComputerComfort(api);
  if (!comfort) return null;
  return (
    <>
      <ComfortSlider
        label="Volume"
        percent={comfort.volume_percent}
        offReason="This computer has no sound output now."
        onPercentChange={(percent) => choose("volume_percent", percent)}
      />
      <ComfortSlider
        label="Brightness"
        percent={comfort.brightness_percent}
        offReason="Heem cannot set this screen. Use the buttons on the screen."
        onPercentChange={(percent) => choose("brightness_percent", percent)}
      />
    </>
  );
}

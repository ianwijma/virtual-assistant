import { Select, SettingsField } from "@heem/ui";
import { useEffect, useState } from "react";
import {
  type MicrophoneApi,
  type MicrophoneInput,
  microphoneOptions,
} from "./microphone";

/**
 * The Microphone row of the Sound group, desktop only. It acts at once, not
 * through the draft: the choice is kept on this desktop and an open microphone
 * switches to it.
 */
export function MicrophoneSetting({
  api,
  missing = [],
}: {
  api: MicrophoneApi;
  /** What of this computer's sound does not work now, in whole sentences. */
  missing?: string[];
}) {
  const [listed, setListed] = useState<MicrophoneInput[]>([]);
  const [chosen, setChosen] = useState<MicrophoneInput | null>(null);
  useEffect(() => {
    let stopped = false;
    void Promise.all([api.inputs(), api.chosen()])
      .then(([inputs, input]) => {
        if (stopped) return;
        setListed(inputs);
        setChosen(input);
      })
      .catch(() => {});
    return () => {
      stopped = true;
    };
  }, [api]);
  return (
    <SettingsField label="Microphone" className="px-pad py-3">
      <Select
        aria-label="Microphone"
        options={microphoneOptions(listed, chosen)}
        value={chosen?.microphone_device_id ?? ""}
        onValueChange={(next) => {
          const before = chosen;
          const input =
            listed.find(
              (candidate) => candidate.microphone_device_id === next,
            ) ?? null;
          setChosen(input);
          api
            .choose(input ?? { microphone_device_id: "", microphone_name: "" })
            .catch(() => setChosen(before));
        }}
      />
      {missing.map((words) => (
        <span key={words} role="status" className="type-caption text-danger">
          {words}
        </span>
      ))}
    </SettingsField>
  );
}

import { Select, SettingsField } from "@heem/ui";
import { useEffect, useState } from "react";
import { type MicrophoneApi, microphoneOptions } from "./microphone";

/**
 * The Microphone row of the Sound group, desktop only. It acts at once, not
 * through the draft: the choice is kept on this desktop and takes effect the
 * next time the microphone opens.
 */
export function MicrophoneSetting({ api }: { api: MicrophoneApi }) {
  const [listed, setListed] = useState<string[]>([]);
  const [chosen, setChosen] = useState("");
  useEffect(() => {
    let stopped = false;
    void Promise.all([api.inputs(), api.chosen()])
      .then(([names, name]) => {
        if (stopped) return;
        setListed(names);
        setChosen(name);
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
        value={chosen}
        onValueChange={(next) => {
          const before = chosen;
          setChosen(next);
          api.choose(next).catch(() => setChosen(before));
        }}
      />
    </SettingsField>
  );
}

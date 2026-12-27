import { Banner, Button, Setting, SettingsGroup, Toggle } from "@heem/ui";
import { useCallback, useEffect, useState } from "react";
import type { PhoneListening, PhoneSettingsApi } from "./phoneSettings";

/**
 * When this phone hears the wake word. It acts at once, not through the draft:
 * a microphone that is switched off closes now.
 */
export function usePhoneListening(api: PhoneSettingsApi | undefined) {
  const [setting, setSetting] = useState<PhoneListening>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    if (!api) return;
    let stopped = false;
    api
      .listening()
      .then((read) => {
        if (!stopped) setSetting(read);
      })
      .catch((reason) => {
        if (!stopped) setError(String(reason));
      });
    return () => {
      stopped = true;
    };
  }, [api]);
  const change = useCallback(
    (changed: Partial<PhoneListening>) => {
      if (!api || !setting) return;
      const next = { ...setting, ...changed };
      setSetting(next);
      setError(undefined);
      api.chooseListening(next).catch((reason) => {
        setSetting(setting);
        setError(String(reason));
      });
    },
    [api, setting],
  );
  return { setting, error, change };
}

const rows = [
  { name: "whileAppOpen", title: "While the app is open" },
  {
    name: "whileAppClosed",
    title: "While the app is closed",
    description: "Also when you swiped it away.",
  },
  { name: "whileLocked", title: "While the phone is locked" },
] as const;

/** The page Listening of the Voice group, on a phone or tablet. */
export function PhoneListeningPage({
  listening: { setting, error, change },
  tablet = false,
  voiceRecorded,
  onRecordVoice,
}: {
  listening: ReturnType<typeof usePhoneListening>;
  tablet?: boolean;
  /** Undefined while not known. Closed and locked need the voice. */
  voiceRecorded?: boolean;
  onRecordVoice?: () => void;
}) {
  if (!setting) return error ? <Banner kind="error">{error}</Banner> : null;
  return (
    <div className="flex flex-col gap-4 py-3">
      {error ? <Banner kind="error">{error}</Banner> : null}
      <SettingsGroup heading="Hears the wake word">
        {rows.map((row) => {
          const needsVoice = row.name !== "whileAppOpen" && !voiceRecorded;
          const title =
            tablet && row.name === "whileLocked"
              ? "While the tablet is locked"
              : row.title;
          return (
            <Setting
              key={row.name}
              title={title}
              description={"description" in row ? row.description : undefined}
            >
              <Toggle
                aria-label={title}
                disabled={needsVoice}
                checked={setting[row.name] && !needsVoice}
                onCheckedChange={(on) => change({ [row.name]: on })}
              />
            </Setting>
          );
        })}
      </SettingsGroup>
      {voiceRecorded === false ? (
        <Banner
          kind="warning"
          action={
            onRecordVoice ? (
              <Button size="small" onClick={onRecordVoice}>
                Record your voice
              </Button>
            ) : null
          }
        >
          Record your voice first. With the app closed or the{" "}
          {tablet ? "tablet" : "phone"} locked it answers only you.
        </Banner>
      ) : null}
    </div>
  );
}

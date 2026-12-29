// The rows of the group "Updates". Both act at once, past the draft and its
// Save bar.

import { Button, Setting, Toggle } from "@heem/ui";
import { useEffect, useState } from "react";
import type { AppUpdateApi, AppUpdateStatus } from "./appUpdate";

const candidatesTitle = "Release candidates";
const candidatesDescription =
  "Also offer early versions. They can have faults.";
const checkWords = "Check now";

/** When the last look was, as the version's row says it. */
export function lastCheckWords(status: AppUpdateStatus, now: number): string {
  if (status.checkFailed) return "The last check did not work";
  if (status.lastCheckedAt === null) return "Not checked yet";
  const minutes = Math.floor((now - Date.parse(status.lastCheckedAt)) / 60_000);
  if (minutes < 1) return "Checked just now";
  const [count, unit] =
    minutes < 60
      ? [minutes, "minute"]
      : minutes < 24 * 60
        ? [Math.floor(minutes / 60), "hour"]
        : [Math.floor(minutes / (24 * 60)), "day"];
  return `Checked ${count} ${unit}${count === 1 ? "" : "s"} ago`;
}

/** What a search of the settings finds these rows by. */
export const updateSearchTexts = (status: AppUpdateStatus) => [
  "Updates",
  `Heem ${status.installedVersion}`,
  lastCheckWords(status, Date.now()),
  checkWords,
  candidatesTitle,
  candidatesDescription,
];

export function UpdateRows({
  api,
  status,
}: {
  api: AppUpdateApi;
  status: AppUpdateStatus;
}) {
  // The minutes go on while the page is open.
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), 60_000);
    return () => window.clearInterval(timer);
  }, [status.lastCheckedAt]);
  const run = (command: Promise<void>) => {
    command.catch((error) => console.warn("settings: app update", error));
  };
  return (
    <>
      <Setting
        title={`Heem ${status.installedVersion}`}
        description={
          <span aria-live="polite">{lastCheckWords(status, now)}</span>
        }
      >
        <Button
          size="small"
          waiting={status.checking}
          onClick={() => run(api.check())}
        >
          {checkWords}
        </Button>
      </Setting>
      <Setting title={candidatesTitle} description={candidatesDescription}>
        <Toggle
          aria-label={candidatesTitle}
          checked={status.releaseCandidatesAllowed}
          onCheckedChange={(next) => run(api.allowReleaseCandidates(next))}
        />
      </Setting>
    </>
  );
}

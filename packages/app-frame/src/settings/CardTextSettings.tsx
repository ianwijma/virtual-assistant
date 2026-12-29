import { Banner, Select, Setting, SettingsField, Toggle } from "@heem/ui";
import { useEffect, useState } from "react";
import type { CardDetail } from "../notifications/cardDetail";
import {
  type CardTextApi,
  type CardTextStatus,
  cardDetailOptions,
  noticingWords,
} from "./cardText";

const detailLabel = "What cards show while you share your screen";
const switchLabel = "Hide the text of cards";

/** What a search in the settings looks through. */
export const cardTextSearchTexts = [detailLabel, switchLabel];

/** The rows of the Notifications group, on a person's own computer. */
export function CardTextSettings({ api }: { api: CardTextApi }) {
  const [status, setStatus] = useState<CardTextStatus>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let current = true;
    let eventSeen = false;
    const stop = api.onStatus(
      (next) => {
        eventSeen = true;
        setStatus(next);
      },
      () => {
        api
          .read()
          .then((next) => current && !eventSeen && setStatus(next))
          .catch((error) => console.warn("settings: no card text", error));
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);
  if (!status) return null;
  const keep = (change: Promise<void>) => {
    setFailed(false);
    change.catch(() => setFailed(true));
  };
  const showsEverything = status.detailWhileShared === "everything";
  return (
    <>
      {failed ? (
        <Banner kind="error">
          This holds now, but it could not be kept for the next start.
        </Banner>
      ) : null}
      <SettingsField label={detailLabel} className="px-pad py-3">
        <Select
          aria-label={detailLabel}
          options={cardDetailOptions}
          value={status.detailWhileShared}
          onValueChange={(next) => keep(api.chooseDetail(next as CardDetail))}
        />
        <span className="type-label text-text-2">
          {noticingWords[status.noticing]}
        </span>
      </SettingsField>
      <Setting
        title={switchLabel}
        description={
          showsEverything
            ? "Cards show everything now, also while you share. Choose something else above first."
            : "Cards act as if you share your screen, until you turn this off. It is in the tray menu too."
        }
        disabled={showsEverything}
      >
        <Toggle
          aria-label={switchLabel}
          checked={status.treatedAsShared && !showsEverything}
          disabled={showsEverything}
          onCheckedChange={(next) => keep(api.treatAsShared(next))}
        />
      </Setting>
    </>
  );
}

/**
 * GNOME loads what places the cards only when the person signs in to the
 * computer. Shown at the top of the settings until then.
 */
export function NewSignInBanner({
  api,
  active,
}: {
  api: CardTextApi;
  /** Asked again each time the settings show. */
  active: boolean;
}) {
  const [needed, setNeeded] = useState(false);
  useEffect(() => {
    if (!active) return;
    let current = true;
    api
      .needsNewSignIn()
      .then((next) => current && setNeeded(next))
      .catch((error) => console.warn("settings: no sign-in state", error));
    return () => {
      current = false;
    };
  }, [api, active]);
  if (!needed) return null;
  return (
    <Banner kind="warning">
      Log out of your computer and in again, once. After that your notification
      cards show at the top right of the screen. Until then they show only in
      Heem's window.
    </Banner>
  );
}

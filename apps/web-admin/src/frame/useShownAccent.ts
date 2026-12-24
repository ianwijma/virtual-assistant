// The accent the signed-in panel shows: the person's own, else the household's
// (docs/design/technical/clients/web-admin.md, decision 323).

import type { Bridge } from "@heem/bridge";
import type { StoredAccent } from "@heem/screens";
import { accentTextCss, lightDarkCss, onAccentCss } from "@heem/ui";
import { useEffect, useState } from "react";
import { createServerHouseholdAccentApi } from "../pages/household/api";
import { createPeopleApi, keptCredential } from "../pages/people/api";

/** Puts the accent on the root element. Gives a function that takes it off. */
function putOnRoot({ name, colours }: StoredAccent): () => void {
  const root = document.documentElement;
  if (!colours) {
    root.classList.add(`accent-${name}`);
    return () => root.classList.remove(`accent-${name}`);
  }
  const main = lightDarkCss(colours.first);
  const properties = {
    "--accent": main,
    "--accent-2": lightDarkCss(colours.second),
    "--on-accent": onAccentCss(main),
    "--accent-text": accentTextCss(main),
    "--backdrop-a": "var(--accent)",
  };
  for (const [property, colour] of Object.entries(properties))
    root.style.setProperty(property, colour ?? null);
  return () => {
    for (const property of Object.keys(properties))
      root.style.removeProperty(property);
  };
}

/**
 * Shows the accent on the page. It reads at start, when the connection is back
 * and when a save of this page is answered.
 */
export function useShownAccent(
  bridge: Bridge,
  person: string | undefined,
  member: boolean,
): void {
  const [shown, setShown] = useState<StoredAccent>();
  useEffect(() => {
    const people = createPeopleApi(bridge, { credential: keptCredential });
    let current = true;
    let newest = 0;
    const read = async () => {
      const asked = ++newest;
      try {
        let accent = person ? await people.readAccent(person) : undefined;
        // The server refuses the household's accent to a member, so a member
        // is not asked for it: Tide stays.
        if (!accent && !member) accent = await people.readHouseholdAccent();
        // A later read may have answered first.
        if (current && asked === newest) setShown(accent);
      } catch (error) {
        console.warn("The accent could not be read.", error);
      }
    };
    // `on` also hears the reply to a save of this page.
    const stops = [
      createServerHouseholdAccentApi(bridge).onReconnect(() => void read()),
      bridge.on("settings.written", () => void read()),
    ];
    void read();
    return () => {
      current = false;
      for (const stop of stops) stop();
    };
  }, [bridge, person, member]);
  useEffect(() => (shown ? putOnRoot(shown) : undefined), [shown]);
}

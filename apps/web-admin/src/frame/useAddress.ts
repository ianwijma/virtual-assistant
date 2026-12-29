import { useEffect, useRef, useState } from "react";
import { NEW_ITEM, type Place, pathOf, placeAt } from "../address";
import { onOpenedLink } from "../openedLink";

/** Where an entry of the browser's history stands among those of the panel. */
type EntryState = { heemEntry?: number };

const entryNow = () => (history.state as EntryState | null)?.heemEntry;

/**
 * Keeps the address in step with what is shown, and follows the browser's Back
 * and Forward and a link that opens in this tab.
 *
 * A place the person went to is a new entry of the history. What the panel
 * settled on by itself is not: the first place, the first person of the list,
 * and the id of what was just added.
 */
export function useAddress({
  shown,
  mustAsk,
  ask,
  goTo,
}: {
  /** What is shown. None while that is not known yet. */
  shown: Place | undefined;
  /** Whether leaving has to ask first. */
  mustAsk: () => boolean;
  /** Asks, and goes when the person lets it. */
  ask: (go: () => void) => void;
  goTo: (place: Place | undefined) => void;
}) {
  // The entry that is on screen.
  const entry = useRef(entryNow() ?? 0);
  // The next address takes the place of the one that is there.
  const settling = useRef(true);
  // Goes up with each arrival, so that the effect also runs when the place
  // that shows stays the same.
  const [arrivals, setArrivals] = useState(0);
  const path = shown && pathOf(shown);
  useEffect(() => {
    if (path === undefined) return;
    const before = placeAt(window.location.pathname);
    const after = placeAt(path);
    const wasAdded =
      before?.item === NEW_ITEM &&
      before.page === after?.page &&
      after.item !== undefined;
    const settled = settling.current || wasAdded;
    settling.current = false;
    if (path === window.location.pathname && entryNow() === entry.current) {
      return;
    }
    if (settled || path === window.location.pathname) {
      history.replaceState({ heemEntry: entry.current }, "", path);
      return;
    }
    entry.current += 1;
    history.pushState({ heemEntry: entry.current }, "", path);
  }, [path, arrivals]);

  const now = useRef({ mustAsk, ask, goTo });
  now.current = { mustAsk, ask, goTo };
  useEffect(() => {
    // The browser goes back to the place that still shows: nothing to follow.
    let returning = false;
    // The person let it go: do not ask again.
    let allowed = false;
    const arrive = () => {
      if (returning) {
        returning = false;
        return;
      }
      // An entry the panel did not make is the newest one.
      const arrived = entryNow() ?? entry.current + 1;
      const steps = arrived - entry.current;
      if (!allowed && steps !== 0 && now.current.mustAsk()) {
        if (entryNow() === undefined) {
          history.replaceState({ heemEntry: arrived }, "");
        }
        // The address stays with what shows, until the person has chosen.
        returning = true;
        history.go(-steps);
        now.current.ask(() => {
          allowed = true;
          history.go(steps);
        });
        return;
      }
      allowed = false;
      entry.current = arrived;
      settling.current = true;
      history.replaceState({ heemEntry: arrived }, "");
      setArrivals((count) => count + 1);
      now.current.goTo(placeAt(window.location.pathname));
    };
    // A link's own entry is read by `openedLink`, which then says so.
    const onPop = () => {
      if (window.location.hash === "") arrive();
    };
    window.addEventListener("popstate", onPop);
    const stopLinks = onOpenedLink(arrive);
    return () => {
      window.removeEventListener("popstate", onPop);
      stopLinks();
    };
  }, []);
}

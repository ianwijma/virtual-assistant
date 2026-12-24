import { useEffect, useState } from "react";

/** At the width of a phone one level shows at a time. */
export const PHONE_QUERY = "(max-width: 599px)";

/** True while the media query matches. */
export function useMedia(queryText: string) {
  const [matches, setMatches] = useState(
    () => window.matchMedia(queryText).matches,
  );
  useEffect(() => {
    const query = window.matchMedia(queryText);
    const update = () => setMatches(query.matches);
    update();
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, [queryText]);
  return matches;
}

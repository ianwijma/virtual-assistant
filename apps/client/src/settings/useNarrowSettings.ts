import { useCallback, useEffect, useRef, useState } from "react";

/** From this width the groups stand beside the page: Tailwind's `md`. */
const wideQuery = "(min-width: 768px)";

/**
 * Below 768 the settings show one thing at a time: the list of groups, or the
 * page of one. A window made narrow while a page is open keeps that page.
 * `startsOnPage`: a page was asked for, so a narrow view skips the list.
 * `beforeChange` runs before the page is drawn for another width.
 */
export function useNarrowSettings(
  startsOnPage: boolean,
  beforeChange: () => void,
): {
  narrow: boolean;
  /** Narrow, and on the list of groups. */
  onList: boolean;
  showList: () => void;
  showPage: () => void;
} {
  const [narrow, setNarrow] = useState(
    () => !window.matchMedia(wideQuery).matches,
  );
  const [listChosen, setListChosen] = useState(narrow && !startsOnPage);
  const before = useRef(beforeChange);
  before.current = beforeChange;
  useEffect(() => {
    const query = window.matchMedia(wideQuery);
    const follow = () => {
      before.current();
      setNarrow(!query.matches);
      if (query.matches) setListChosen(false);
    };
    query.addEventListener("change", follow);
    return () => query.removeEventListener("change", follow);
  }, []);
  const showList = useCallback(() => setListChosen(true), []);
  const showPage = useCallback(() => setListChosen(false), []);
  return { narrow, onList: narrow && listChosen, showList, showPage };
}

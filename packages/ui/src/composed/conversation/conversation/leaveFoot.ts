import { createContext, useContext } from "react";

/** Given by the thread to what stands in it. */
export const LeaveFootContext = createContext<() => void>(() => {});

/**
 * For a card that brings itself into view: the thread then no longer keeps its
 * newest words in view, until the reader is back at the foot. Call it before
 * the scroll. Outside a thread it does nothing.
 */
export function useLeaveFoot(): () => void {
  return useContext(LeaveFootContext);
}

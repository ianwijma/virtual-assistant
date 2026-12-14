import type {
  Bridge,
  ClipboardDeviceHistory,
  ClipboardItemSummary,
} from "@heem/bridge";
import { useEffect, useState } from "react";

/** The most items the launcher asks for at once. */
const historyLimit = 50;

/**
 * The copy history the device holds, newest first, read again when the words
 * change and each time the launcher is shown (`active`). The device's own side
 * folds what the person's other devices copied before it answers. A new
 * `reloadKey` reads it again (after a pin, a delete or an arrival).
 */
export function useClipboardHistory(
  bridge: Bridge,
  query: string,
  active: boolean,
  reloadKey = 0,
): ClipboardItemSummary[] {
  // The rows are kept with the query they answer, so rows of an earlier search
  // are never shown (or pasted) while a new search is pending or has failed.
  const [result, setResult] = useState<{
    query: string;
    items: ClipboardItemSummary[];
  }>({ query: "", items: [] });

  useEffect(() => {
    if (!active) return;
    let stopped = false;
    bridge
      .request("clipboard.device_history_read", {
        query: query.trim() === "" ? undefined : query.trim(),
        limit: historyLimit,
      })
      .then((answer) => {
        if (stopped) return;
        // A failed read (`device_copy.read_failed`) has no list: show none.
        if (answer.type !== "clipboard.device_history") {
          console.warn("launcher: could not read the clipboard", answer.body);
          setResult({ query, items: [] });
          return;
        }
        setResult({
          query,
          items: (answer.body as ClipboardDeviceHistory).clipboard_items,
        });
      })
      .catch((error) => {
        console.warn("launcher: could not read the clipboard", error);
        if (!stopped) setResult({ query, items: [] });
      });
    return () => {
      stopped = true;
    };
  }, [bridge, query, active, reloadKey]);

  return result.query === query ? result.items : [];
}

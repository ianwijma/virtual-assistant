import type { Bridge, ClipboardItemSummary } from "@heem/bridge";
import {
  ClipboardPreview,
  ClipboardPreviewEmpty,
  ClipboardRow,
  ClipboardRowList,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { useClipboardHistory } from "./useClipboardHistory";

export type ClipboardLauncherViewProps = {
  bridge: Bridge;
  /** The words of the launcher's search line. */
  query: string;
  /** The launcher is the screen on show. */
  active: boolean;
  /** An item was put on the system clipboard: the launcher hides. */
  onPasted: () => void;
};

/**
 * The sandbox page of copied html: no scripts, nothing loaded but data pictures,
 * no link destinations, and nothing that can be clicked.
 */
export function previewDocument(cleanedHtml: string): string {
  const page = new DOMParser().parseFromString(cleanedHtml, "text/html");
  for (const element of page.querySelectorAll("*")) {
    for (const name of ["href", "action", "formaction", "srcset", "ping"]) {
      element.removeAttribute(name);
    }
    if (!element.getAttribute("src")?.startsWith("data:"))
      element.removeAttribute("src");
  }
  return `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:"><style>html{pointer-events:none}</style>${page.body.innerHTML}`;
}

/** "now", "4 m", "3 h", "2 d": the one-line row's time. */
export function agoLabel(copiedAt: number, now: number): string {
  const minutes = Math.max(0, Math.floor((now - copiedAt) / 60_000));
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} m`;
  if (minutes < 60 * 24) return `${Math.floor(minutes / 60)} h`;
  return `${Math.floor(minutes / (60 * 24))} d`;
}

function firstLine(text: string): string {
  const line = text.split("\n").find((one) => one.trim() !== "") ?? "";
  return line.trim().slice(0, 120);
}

/**
 * The launcher's clipboard view: the copy history, newest first, filtered by
 * the search line. Enter puts the highlighted item on the system clipboard and
 * hides the launcher. The arrow keys and Enter are caught on the document while
 * the view is mounted, when they come from the launcher's search line.
 */
export function ClipboardLauncherView({
  bridge,
  query,
  active,
  onPasted,
}: ClipboardLauncherViewProps) {
  const items = useClipboardHistory(bridge, query, active);
  const [highlightedId, setHighlightedId] = useState<string | undefined>();
  const [failed, setFailed] = useState(false);
  const current =
    items.find((item) => item.clipboard_item_id === highlightedId) ?? items[0];

  const paste = (item: ClipboardItemSummary) => {
    bridge
      .request("clipboard.device_paste", {
        clipboard_item_id: item.clipboard_item_id,
        plain_text_only: false,
      })
      .then((answer) => {
        if (answer.type === "clipboard.device_pasted") onPasted();
        else {
          console.warn("launcher: could not paste", answer.body);
          setFailed(true);
        }
      })
      .catch((error) => {
        console.warn("launcher: could not paste", error);
        setFailed(true);
      });
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.target instanceof HTMLInputElement) || event.ctrlKey) return;
      const at = items.findIndex(
        (item) => item.clipboard_item_id === current?.clipboard_item_id,
      );
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const next = Math.min(
          items.length - 1,
          Math.max(0, at + (event.key === "ArrowDown" ? 1 : -1)),
        );
        setHighlightedId(items[next]?.clipboard_item_id);
      } else if (event.key === "Enter") {
        event.preventDefault();
        if (current) paste(current);
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  });

  const now = Date.now();
  return (
    <div className="flex min-h-[0] flex-1 flex-col">
      <div className="min-h-[0] flex-1 overflow-y-auto p-2">
        {items.length === 0 ? (
          <ClipboardPreviewEmpty>
            {query.trim() === ""
              ? "Nothing was copied yet."
              : `Nothing matches “${query.trim()}”.`}
          </ClipboardPreviewEmpty>
        ) : (
          <ClipboardRowList inset>
            {items.map((item) => (
              <ClipboardRow
                key={item.clipboard_item_id}
                inline
                kind="text"
                title={firstLine(item.plain_text)}
                when={agoLabel(item.copied_at, now)}
                pinned={item.pinned}
                selected={item.clipboard_item_id === current?.clipboard_item_id}
                onChoose={() => paste(item)}
              />
            ))}
          </ClipboardRowList>
        )}
      </div>
      {current ? (
        <div className="max-h-[45%] flex-none overflow-y-auto border-line border-t border-solid">
          {current.cleaned_html !== undefined ? (
            <iframe
              title="Copied HTML"
              sandbox=""
              srcDoc={previewDocument(current.cleaned_html)}
              className="m-3 mb-0 h-28 w-[calc(100%-1.5rem)] rounded-md border border-line border-solid bg-white"
            />
          ) : null}
          <ClipboardPreview
            entryId={current.clipboard_item_id}
            kind="text"
            label={current.content_kind === "html" ? "Copied HTML" : "Text"}
            text={current.plain_text}
            pinned={current.pinned}
            facts={[
              { term: "Copied", detail: agoLabel(current.copied_at, now) },
              ...(current.source_app_name !== undefined
                ? [{ term: "From", detail: current.source_app_name }]
                : []),
            ]}
            note={failed ? "Could not put it on the clipboard." : undefined}
          />
        </div>
      ) : null}
    </div>
  );
}
